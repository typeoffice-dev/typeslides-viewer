//! The lines edit mode draws over the slide that are no part of it: the grid's lines
//! (「눈금선」) and the drawing guides (「안내선」). Both are the owner's to name each frame and
//! cost a line each, however large the deck.
//!
//! Gridlines are drawn every `k` spacings, `k` the first of 1, 2, 5, 10, 20, 50, … that puts them
//! at least [`MIN_GAP`] screen points apart, so they thin out as the slide is zoomed out
//! (PowerPoint 16.114 drew them every ten spacings, two centimetres, at 119 %). A guide is drawn
//! across the whole edit area, as PowerPoint draws it.

use egui::{Painter, Rect, Shape, Stroke, pos2};

use crate::edit::{Grid, SmartLine};
use typecore_canvas::style::OverlayStyle;
use typecore_canvas::transform::SlideTransform;

/// The least distance, in screen points, between two gridlines drawn.
pub const MIN_GAP: f32 = 40.0;

/// A drawing guide: a line across the slide at `at` slide px from its top (`horizontal`) or its
/// left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    pub horizontal: bool,
    pub at: f64,
}

/// What the owner asks drawn over the slide: the grid's lines, and the guides.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewLines {
    pub grid: Option<Grid>,
    pub guides: Vec<Guide>,
}

/// How many spacings apart gridlines are drawn at `scale` screen points a slide px.
#[must_use]
pub fn gridline_step(spacing: f64, scale: f32) -> u32 {
    let gap = spacing * f64::from(scale);
    let mut decade = 1u32;
    while decade < 1_000_000 {
        for m in [1, 2, 5] {
            let k = m * decade;
            if gap * f64::from(k) >= f64::from(MIN_GAP) {
                return k;
            }
        }
        decade *= 10;
    }
    decade
}

/// The positions, in slide px, of the gridlines drawn across `0..length` of a grid through
/// `origin` every `spacing`, every `step` of them.
fn positions(origin: f64, spacing: f64, step: u32, length: f64) -> impl Iterator<Item = f64> {
    let every = spacing * f64::from(step);
    let first = origin - (origin / every).floor() * every;
    (0..)
        .map(move |i| first + f64::from(i) * every)
        .take_while(move |p| *p <= length)
}

/// Draws `lines` over the slide of `size` slide px placed by `t`, within `area` (the edit area).
pub fn paint(
    painter: &Painter,
    t: &SlideTransform,
    size: (f64, f64),
    area: Rect,
    lines: &ViewLines,
    style: &OverlayStyle,
) {
    let stroke = Stroke::new(style.stroke, style.muted);
    if let Some(g) = lines.grid {
        let step = gridline_step(g.spacing.0.min(g.spacing.1), t.scale);
        for x in positions(g.origin.0, g.spacing.0, step, size.0) {
            let (a, b) = (t.to_screen(x, 0.0), t.to_screen(x, size.1));
            painter.extend(Shape::dotted_line(
                &[a, b],
                style.muted,
                style.dash.1,
                style.stroke / 2.0,
            ));
        }
        for y in positions(g.origin.1, g.spacing.1, step, size.1) {
            let (a, b) = (t.to_screen(0.0, y), t.to_screen(size.0, y));
            painter.extend(Shape::dotted_line(
                &[a, b],
                style.muted,
                style.dash.1,
                style.stroke / 2.0,
            ));
        }
    }
    for guide in &lines.guides {
        let at = if guide.horizontal {
            t.to_screen(0.0, guide.at).y
        } else {
            t.to_screen(guide.at, 0.0).x
        };
        let (a, b) = if guide.horizontal {
            (pos2(area.left(), at), pos2(area.right(), at))
        } else {
            (pos2(at, area.top()), pos2(at, area.bottom()))
        };
        painter.extend(Shape::dashed_line(
            &[a, b],
            stroke,
            style.dash.0,
            style.dash.1,
        ));
    }
}

/// Draws the smart guides of a move in progress, placed by `t`.
pub fn paint_smart(
    painter: &Painter,
    t: &SlideTransform,
    lines: &[SmartLine],
    style: &OverlayStyle,
) {
    let stroke = Stroke::new(style.stroke, style.smart_guide);
    for l in lines {
        let (a, b) = if l.horizontal {
            (t.to_screen(l.from, l.at), t.to_screen(l.to, l.at))
        } else {
            (t.to_screen(l.at, l.from), t.to_screen(l.at, l.to))
        };
        painter.extend(Shape::dashed_line(
            &[a, b],
            stroke,
            style.dash.0,
            style.dash.1,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gridlines_thin_out_by_one_two_five_steps_until_forty_points_apart() {
        // The new presentation's spacing (72008 EMU, 7.56 slide px) at 119 % of a point a px.
        let spacing = 72_008.0 / 9525.0;
        assert_eq!(gridline_step(spacing, 0.75 * 1.19 * 1.0), 10);
        assert_eq!(gridline_step(spacing, 6.0), 1);
        assert_eq!(gridline_step(spacing, 3.0), 2);
        assert_eq!(gridline_step(spacing, 1.5), 5);
    }

    #[test]
    fn gridlines_stand_on_the_grid_through_the_slide_centre() {
        let at: Vec<f64> = positions(15.0, 10.0, 1, 40.0).collect();
        assert_eq!(at, vec![5.0, 15.0, 25.0, 35.0]);
        let at: Vec<f64> = positions(15.0, 10.0, 2, 40.0).collect();
        assert_eq!(at, vec![15.0, 35.0]);
    }
}
