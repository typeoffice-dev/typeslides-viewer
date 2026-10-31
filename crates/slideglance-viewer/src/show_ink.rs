//! What the show's tools hold (viewer.md 「보기」 슬라이드 쇼, 「펜」): the tool the pointer
//! works with, the ink drawn on each slide, the laser pointer's place, the slide zoom, the
//! black or white screen, the all-slides grid and the slide number typed before Return.
//!
//! Ink is kept per slide by the slide's key, so a writer's edit that adds, moves or hides
//! slides leaves each slide's ink on it, and it is held in slide heights (a point's x and y
//! divided by the slide's height), so the show, the presenter view and a zoomed slide draw the
//! same strokes at their own sizes. Each slide holds at most [`MAX_STROKES`] strokes and each
//! stroke [`MAX_POINTS`] points; the show drops all of it when it ends, and nothing is saved.
//!
//! Measured on PowerPoint 16.114 (synthesized input and screen captures; REA could not reach
//! the show's input handling in the stripped main binary):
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

use egui::{Pos2, Rect, Vec2, pos2, vec2};
use slideglance_look::tokens::show::{SLIDE_ZOOM, ZOOM_ARROW_STEP};

use crate::components::GridKey;
use crate::normal::ListMotion;

/// The most strokes a slide keeps: a stroke past it takes the place of the slide's oldest.
pub(crate) const MAX_STROKES: usize = 1024;
/// The most points a stroke keeps: a drag past it draws no further.
pub(crate) const MAX_POINTS: usize = 4096;
/// The most digits typed before Return that are read.
const MAX_DIGITS: usize = 6;

/// What the pointer does on the show's slide.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tool {
    /// A press steps on.
    #[default]
    Arrow,
    /// A drag draws ink in the pen's colour.
    Pen,
    /// A drag draws the highlighter's translucent ink.
    Highlighter,
    /// A press or a drag takes away the strokes it touches.
    Eraser,
    /// The pointer is a dot of the laser's colour.
    Laser,
    /// A press magnifies the slide where it lands.
    Zoom,
}

impl Tool {
    /// Whether a press on the slide is the tool's, not a step.
    pub(crate) fn takes_presses(self) -> bool {
        self != Tool::Arrow
    }
}

/// A pen colour: one of the pen menu's (`slideglance_look::tokens::show::INK_COLORS`), or
/// the one the deck's show settings state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InkColor {
    Menu(usize),
    Rgb(u8, u8, u8),
}

/// How a stroke's nib draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Nib {
    /// A round nib, opaque.
    Pen,
    /// A flat nib standing upright, translucent.
    Highlighter,
}

/// One stroke of ink: its nib, its colour (the highlighter has its own) and its points in slide heights.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stroke {
    pub(crate) nib: Nib,
    pub(crate) color: InkColor,
    pub(crate) points: Vec<Pos2>,
}

impl Stroke {
    /// Whether `at` (in slide heights) lies within `reach` of the stroke's line.
    fn touches(&self, at: Pos2, reach: f32) -> bool {
        let mut points = self.points.iter();
        let Some(first) = points.next() else {
            return false;
        };
        if self.points.len() == 1 {
            return first.distance(at) <= reach;
        }
        let mut from = *first;
        points.any(|to| {
            let near = distance_to_segment(at, from, *to) <= reach;
            from = *to;
            near
        })
    }
}

fn distance_to_segment(at: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let length = ab.length_sq();
    let t = if length > 0.0 {
        ((at - a).dot(ab) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    at.distance(a + ab * t)
}

/// The ink of the show, per slide key.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ink {
    slides: HashMap<String, Vec<Stroke>>,
    /// The stroke a drag draws now, and the slide it is on.
    drawing: Option<(String, Stroke)>,
}

impl Ink {
    /// The strokes kept on the slide `key`.
    pub(crate) fn strokes(&self, key: &str) -> &[Stroke] {
        self.slides.get(key).map_or(&[], Vec::as_slice)
    }

    /// The stroke a drag draws on the slide `key`, if one does.
    pub(crate) fn drawing(&self, key: &str) -> Option<&Stroke> {
        self.drawing
            .as_ref()
            .filter(|(k, _)| k == key)
            .map(|(_, s)| s)
    }

    /// Whether the slide `key` holds ink.
    pub(crate) fn has(&self, key: &str) -> bool {
        self.slides.get(key).is_some_and(|s| !s.is_empty())
    }

    /// Starts a stroke at `at` on the slide `key`.
    pub(crate) fn start(&mut self, key: &str, nib: Nib, color: InkColor, at: Pos2) {
        self.end();
        self.drawing = Some((
            key.to_owned(),
            Stroke {
                nib,
                color,
                points: vec![at],
            },
        ));
    }

    /// Takes the stroke being drawn on to `at`.
    pub(crate) fn extend(&mut self, at: Pos2) {
        if let Some((_, stroke)) = &mut self.drawing
            && stroke.points.len() < MAX_POINTS
            && stroke.points.last() != Some(&at)
        {
            stroke.points.push(at);
        }
    }

    /// Keeps the stroke being drawn on its slide, past the slide's oldest when it holds
    /// [`MAX_STROKES`].
    pub(crate) fn end(&mut self) {
        let Some((key, stroke)) = self.drawing.take() else {
            return;
        };
        let strokes = self.slides.entry(key).or_default();
        if strokes.len() >= MAX_STROKES {
            strokes.remove(0);
        }
        strokes.push(stroke);
    }

    /// Takes away every stroke of the slide `key` that `at` lies within `reach` of, and says
    /// whether one went.
    pub(crate) fn erase(&mut self, key: &str, at: Pos2, reach: f32) -> bool {
        let Some(strokes) = self.slides.get_mut(key) else {
            return false;
        };
        let before = strokes.len();
        strokes.retain(|s| !s.touches(at, reach + nib_reach(s.nib)));
        strokes.len() != before
    }

    /// Takes away all of the slide `key`'s ink.
    pub(crate) fn clear(&mut self, key: &str) {
        self.slides.remove(key);
        if self.drawing.as_ref().is_some_and(|(k, _)| k == key) {
            self.drawing = None;
        }
    }

    /// How many strokes the show keeps in all.
    #[cfg(test)]
    pub(crate) fn count(&self) -> usize {
        self.slides.values().map(Vec::len).sum()
    }
}

/// Half the widest part of a nib, in slide heights.
fn nib_reach(nib: Nib) -> f32 {
    use slideglance_look::tokens::show::{HIGHLIGHTER_NIB, PEN_WIDTH};
    match nib {
        Nib::Pen => PEN_WIDTH / 2.0,
        Nib::Highlighter => HIGHLIGHTER_NIB.y / 2.0,
    }
}

/// A slide magnified [`SLIDE_ZOOM`] times about a point of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SlideZoom {
    /// The point that stays where it was, in slide heights.
    focus: Pos2,
    /// How far the magnified slide was moved since, in slide heights of the slide as fitted.
    moved: Vec2,
}

impl SlideZoom {
    /// The zoom about the point `at` of the slide fitted to `fitted`.
    pub(crate) fn at(fitted: Rect, at: Pos2) -> Self {
        let h = fitted.height().max(1.0);
        SlideZoom {
            focus: pos2((at.x - fitted.left()) / h, (at.y - fitted.top()) / h),
            moved: Vec2::ZERO,
        }
    }

    /// Where the magnified slide stands for the slide fitted to `fitted`: its focus stays in
    /// place, moved by the drags, and it covers the whole of `fitted`.
    pub(crate) fn rect(&self, fitted: Rect) -> Rect {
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
    pub(crate) fn drag(&mut self, fitted: Rect, by: Vec2) {
        let shown = self.rect(fitted);
        let h = fitted.height().max(1.0);
        self.moved += by / h;
        // The move kept is the one the cover allows, so a drag past the edge is not stored.
        let kept = self.rect(fitted).min - shown.min;
        self.moved += (kept - by) / h;
    }

    /// Moves the magnified slide one arrow step `toward` (x and y each -1, 0 or 1) on a screen
    /// `width` wide: the slide moves the other way, so the view goes toward it.
    pub(crate) fn step(&mut self, fitted: Rect, toward: Vec2, width: f32) {
        self.drag(fitted, -toward * width * ZOOM_ARROW_STEP);
    }
}

/// The colour that covers the slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Blank {
    Black,
    White,
}

/// The slide number typed before Return.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Digits(String);

impl Digits {
    /// Takes the digit `d` (0-9).
    pub(crate) fn push(&mut self, d: u8) {
        if self.0.len() < MAX_DIGITS {
            self.0.push(char::from(b'0' + d.min(9)));
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    /// The deck index the digits go to in a deck of `count` slides: 0 goes to the first, a
    /// number past the last to the last; `None` with no digits or no slides. The digits are
    /// dropped.
    pub(crate) fn take(&mut self, count: usize) -> Option<usize> {
        let number: usize = std::mem::take(&mut self.0).parse().ok()?;
        (count > 0).then(|| number.clamp(1, count) - 1)
    }
}

/// The show's tools: the one the pointer works with, the ink, the laser's place, the zoom, the
/// blank screen, the grid and the digits typed.
#[derive(Clone, Debug)]
pub(crate) struct ShowInk {
    pub(crate) tool: Tool,
    /// The pen's colour.
    pub(crate) pen: InkColor,
    /// The laser pointer's colour, by its place in the laser's colours.
    pub(crate) laser: usize,
    pub(crate) ink: Ink,
    /// Where the laser pointer stands, in slide heights of the slide shown.
    pub(crate) pointer: Option<Pos2>,
    pub(crate) zoom: Option<SlideZoom>,
    pub(crate) blank: Option<Blank>,
    /// Whether the all-slides grid covers the show.
    pub(crate) grid: bool,
    /// The slide the grid's keys chose, none until a key moves the choice; and the keys
    /// pressed over the grid this frame.
    pub(crate) grid_chosen: Option<usize>,
    pub(crate) grid_keys: Vec<GridKey>,
    /// Which way the grid's rows last scrolled, for the rows drawn ahead.
    pub(crate) grid_motion: ListMotion,
    pub(crate) digits: Digits,
    /// Whether the 「기타 슬라이드 쇼 옵션」 command asked for its menu to open.
    pub(crate) more_asked: bool,
    /// The slide the tools last stood on.
    at: Option<usize>,
    /// How far two fingers on the screen were drawn together or spread since they touched.
    pub(crate) pinch: Option<f32>,
    /// Whether a finger held down is the laser pointer, and whether the press it ends takes no
    /// step.
    pub(crate) held_laser: bool,
    pub(crate) swallow_press: bool,
}

impl Default for ShowInk {
    fn default() -> Self {
        ShowInk::new(InkColor::Menu(0), 0)
    }
}

impl ShowInk {
    /// The tools of a show starting with the pen `pen` and the laser `laser`.
    pub(crate) fn new(pen: InkColor, laser: usize) -> Self {
        ShowInk {
            tool: Tool::Arrow,
            pen,
            laser,
            ink: Ink::default(),
            pointer: None,
            zoom: None,
            blank: None,
            grid: false,
            grid_chosen: None,
            grid_keys: Vec::new(),
            grid_motion: ListMotion::default(),
            digits: Digits::default(),
            more_asked: false,
            at: None,
            pinch: None,
            held_laser: false,
            swallow_press: false,
        }
    }

    /// Turns `tool` on, or back to the arrow when it is on already and `toggles`.
    pub(crate) fn choose(&mut self, tool: Tool, toggles: bool) {
        self.ink.end();
        self.tool = match toggles && self.tool == tool {
            true => Tool::Arrow,
            false => tool,
        };
        if self.tool != Tool::Laser {
            self.pointer = None;
        }
        if self.tool != Tool::Zoom {
            self.zoom = None;
        }
    }

    /// Covers the slide with `blank`, or uncovers it when it is covered already: B again
    /// uncovers, and so does W over black.
    pub(crate) fn cover(&mut self, blank: Blank) {
        self.blank = match self.blank {
            Some(_) => None,
            None => Some(blank),
        };
    }

    /// What Escape does before it ends the show: closes the grid, uncovers the slide, leaves
    /// the zoom, turns the tool off; `false` when there is none of these.
    pub(crate) fn escape(&mut self) -> bool {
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
    pub(crate) fn follow(&mut self, at: Option<usize>) {
        if self.at != at {
            self.at = at;
            self.left_slide();
        }
    }

    /// The show went to another slide: the zoom and a stroke being drawn end there.
    pub(crate) fn left_slide(&mut self) {
        self.ink.end();
        self.zoom = None;
        self.pointer = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke_at(ink: &mut Ink, key: &str, from: Pos2, to: Pos2) {
        ink.start(key, Nib::Pen, InkColor::Menu(0), from);
        ink.extend(to);
        ink.end();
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
    fn a_slide_keeps_at_most_its_bound_of_strokes_and_points() {
        let mut ink = Ink::default();
        for i in 0..MAX_STROKES + 5 {
            stroke_at(&mut ink, "a", pos2(i as f32, 0.0), pos2(i as f32, 1.0));
        }
        assert_eq!(ink.count(), MAX_STROKES);
        // The oldest went first.
        assert_eq!(ink.strokes("a")[0].points[0], pos2(5.0, 0.0));
        ink.start("a", Nib::Pen, InkColor::Menu(0), pos2(0.0, 0.0));
        for i in 0..MAX_POINTS + 10 {
            ink.extend(pos2(i as f32 + 1.0, 0.0));
        }
        assert_eq!(ink.drawing("a").map(|s| s.points.len()), Some(MAX_POINTS));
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
