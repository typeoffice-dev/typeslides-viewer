//! The grid shapes snap to while it is on, as PowerPoint 16.114 snaps them (measured):
//!
//! - its lines stand at the slide's centre and every spacing either side of it;
//! - a move puts the top-left corner of the element pressed on the nearest grid point (the
//!   others selected move as far), from the
//!   whole distance the pointer went (a drag in one step or in twenty lands alike);
//! - a resize puts each edge the handle drags on the nearest line and leaves the others;
//! - an arrow press moves the edge leading the way as a press off the grid moves it (a screen
//!   point), then on to the first line at or beyond it: one spacing once the edge stands on a
//!   line;
//! - ⇧ still snaps while it holds the move to one direction, and no modifier suspends
//!   snapping; a copy made by a drag with ⌥ or ⌃ lands where the pointer put it.
//!
//! Every answer is a few sums over the box of what is moved: constant work per pointer move.

use slideglance_draw::{Affine, NodeKey, Rect};

use super::box_of;
use typecore_canvas::handle::Side;
use typecore_canvas::hit::Answers;

/// The slack, in spacings, of a place written back to the source and read again: an edge this
/// near a line stands on it.
const EPSILON: f64 = 1e-6;

/// A grid on the slide: where its lines cross at the slide's centre, and its spacing across
/// and down, in slide px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub origin: (f64, f64),
    pub spacing: (f64, f64),
}

impl Grid {
    /// The grid of a slide `width` × `height` slide px with lines `spacing` slide px apart.
    #[must_use]
    pub fn centred(width: f64, height: f64, spacing: (f64, f64)) -> Option<Self> {
        (spacing.0 > 0.0 && spacing.1 > 0.0 && spacing.0.is_finite() && spacing.1.is_finite())
            .then_some(Self {
                origin: (width / 2.0, height / 2.0),
                spacing,
            })
    }

    /// The line nearest `v` along one direction.
    fn nearest(origin: f64, spacing: f64, v: f64) -> f64 {
        origin + ((v - origin) / spacing).round() * spacing
    }

    /// The first line at or beyond `v` going forward (`ahead`) or back.
    fn beyond(origin: f64, spacing: f64, v: f64, ahead: bool) -> f64 {
        let at = (v - origin) / spacing;
        let k = if ahead {
            (at - EPSILON).ceil()
        } else {
            (at + EPSILON).floor()
        };
        origin + k * spacing
    }

    /// The distance a move of `by` turns into when the top-left corner of `bounds` snaps to
    /// the nearest grid point.
    #[must_use]
    pub fn moved(&self, bounds: Rect, by: (f64, f64)) -> (f64, f64) {
        (
            Self::nearest(self.origin.0, self.spacing.0, bounds.x + by.0) - bounds.x,
            Self::nearest(self.origin.1, self.spacing.1, bounds.y + by.1) - bounds.y,
        )
    }

    /// The distance an arrow press in the direction `(sx, sy)` (each −1, 0 or 1) moves
    /// `bounds` when a press off the grid moves `step` slide px: the leading edge moved by `step`,
    /// then on to the first line at or beyond it.
    #[must_use]
    pub fn nudged(&self, bounds: Rect, sx: f64, sy: f64, step: f64) -> (f64, f64) {
        let along = |origin: f64, spacing: f64, low: f64, high: f64, s: f64| {
            if s > 0.0 {
                Self::beyond(origin, spacing, high + step, true) - high
            } else if s < 0.0 {
                Self::beyond(origin, spacing, low - step, false) - low
            } else {
                0.0
            }
        };
        (
            along(self.origin.0, self.spacing.0, bounds.x, bounds.right(), sx),
            along(self.origin.1, self.spacing.1, bounds.y, bounds.bottom(), sy),
        )
    }

    /// `frame` (left, top, width, height) after a drag of the handle `side`: each edge the
    /// handle drags on its nearest line, the other edges where they are.
    #[must_use]
    pub fn resized(&self, side: Side, frame: Rect) -> Rect {
        let (mut left, mut top, mut right, mut bottom) =
            (frame.x, frame.y, frame.right(), frame.bottom());
        let (ox, oy) = self.origin;
        let (gx, gy) = self.spacing;
        if matches!(side, Side::TopLeft | Side::Left | Side::BottomLeft) {
            left = Self::nearest(ox, gx, left);
        }
        if matches!(side, Side::TopRight | Side::Right | Side::BottomRight) {
            right = Self::nearest(ox, gx, right);
        }
        if matches!(side, Side::TopLeft | Side::Top | Side::TopRight) {
            top = Self::nearest(oy, gy, top);
        }
        if matches!(side, Side::BottomLeft | Side::Bottom | Side::BottomRight) {
            bottom = Self::nearest(oy, gy, bottom);
        }
        Rect::new(left, top, right - left, bottom - top)
    }
}

/// The box on the slide that holds every element of `keys`: each by its turned box, or by the
/// box it is drawn in where it has no edit geometry.
pub(super) fn bounds_of(slide: &dyn Answers, keys: &[NodeKey]) -> Option<Rect> {
    keys.iter()
        .filter_map(|k| match slide.element(k) {
            Some(e) => Rect::covering(e.corners()),
            None => box_of(slide.boxes(), k),
        })
        .reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            Rect::new(
                x,
                y,
                a.right().max(b.right()) - x,
                a.bottom().max(b.bottom()) - y,
            )
        })
}

/// Whether an element's frame is stated in the slide's own space, unturned: the frames a
/// resize snaps edge by edge.
pub(super) fn snaps_frame(to_slide: &Affine, rotation: f64) -> bool {
    *to_slide == Affine::IDENTITY && rotation == 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Slide px per pt.
    const PX: f64 = 4.0 / 3.0;
    /// The grid of a new presentation (72008 EMU) on a 960 × 540 pt slide.
    fn grid() -> Grid {
        let s = 72_008.0 / 9525.0;
        Grid::centred(960.0 * PX, 540.0 * PX, (s, s)).unwrap()
    }
    fn pt(r: Rect) -> (f64, f64, f64, f64) {
        (r.x / PX, r.y / PX, r.width / PX, r.height / PX)
    }
    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-3, "{a} against {b}");
    }
    /// The shape PowerPoint 16.114 was measured with: 100.3, 100.3 pt, 120.5 × 60.5 pt.
    fn shape() -> Rect {
        Rect::new(100.3 * PX, 100.3 * PX, 120.5 * PX, 60.5 * PX)
    }

    #[test]
    fn a_move_puts_the_top_left_corner_on_the_nearest_grid_point() {
        for (unsnapped, snapped) in [
            ((136.7235, 124.0176), (134.1348, 122.5820)),
            ((112.1588, 107.9235), (111.4551, 105.5723)),
            ((159.5942, 101.1471), (156.8145, 99.9024)),
        ] {
            let by = ((unsnapped.0 - 100.3) * PX, (unsnapped.1 - 100.3) * PX);
            let (dx, dy) = grid().moved(shape(), by);
            close(100.3 + dx / PX, snapped.0);
            close(100.3 + dy / PX, snapped.1);
        }
    }

    #[test]
    fn a_resize_puts_the_dragged_edges_on_their_nearest_lines() {
        let g = grid();
        let s = shape();
        let right = g.resized(
            Side::Right,
            Rect::new(s.x, s.y, s.width + 23.3 * PX, s.height),
        );
        close(pt(right).2, 141.5633);
        close(pt(right).0, 100.3);
        let corner = g.resized(
            Side::BottomRight,
            Rect::new(s.x, s.y, s.width + 17.9 * PX, s.height + 13.4 * PX),
        );
        close(pt(corner).2, 135.8934);
        close(pt(corner).3, 73.3113);
        let left = g.resized(
            Side::Left,
            Rect::new(s.x - 9.7 * PX, s.y, s.width + 9.7 * PX, s.height),
        );
        close(pt(left).0, 88.7754);
        close(pt(left).2, 132.0246);
    }

    #[test]
    fn an_arrow_puts_the_leading_edge_on_the_next_line_then_steps_one_spacing() {
        let g = grid();
        // A press off the grid moved 0.847 pt at the zoom of the measurement (119 %).
        let step = |r: Rect, sx: f64, sy: f64| {
            let (dx, dy) = g.nudged(r, sx, sy, 0.847 * PX);
            Rect::new(r.x + dx, r.y + dy, r.width, r.height)
        };
        let right = step(shape(), 1.0, 0.0);
        close(pt(right).0, 104.3535);
        close(pt(step(right, 1.0, 0.0)).0, 110.0235);
        let down = step(shape(), 0.0, 1.0);
        close(pt(down).1, 101.7715);
        let down = step(down, 0.0, 1.0);
        close(pt(down).1, 107.4414);
        close(pt(step(down, 0.0, -1.0)).1, 105.5723);
        close(pt(step(shape(), -1.0, 0.0)).0, 94.4454);
    }

    #[test]
    fn an_edge_less_than_a_press_short_of_a_line_goes_past_it() {
        let g = grid();
        let line = g.origin.0 + 3.0 * g.spacing.0;
        let near = Rect::new(line - 20.5, 10.0, 20.0, 20.0);
        let (dx, _) = g.nudged(near, 1.0, 0.0, 1.0);
        close(near.right() + dx, line + g.spacing.0);
    }
}
