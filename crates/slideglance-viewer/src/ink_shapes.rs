//! Shape recognition, SlideGlance's own pen aid (viewer.md 「펜 보조 기능」 「도형 인식」): a
//! stroke drawn near a line, an arrow, a triangle, a rectangle or an ellipse becomes that shape,
//! written as ordinary ink strokes along its outline, so PowerPoint opens the same strokes.
//!
//! A stroke is closed when its ends meet within [`CLOSE_SHARE`] of its length. A closed stroke is
//! simplified (Ramer-Douglas-Peucker, tolerance [`SIMPLIFY_SHARE`] of its box's diagonal); the
//! corners left, the vertices turning by more than [`CORNER_TURN`], make a triangle (three) or a
//! quadrilateral (four), squared to the axes when every side lies within [`AXIS_SLACK`] of one.
//! A closed stroke with no corner whose points stand within [`ROUND_SLACK`] of the ellipse fitted
//! to its box becomes that ellipse. An open stroke is a line when it nearly is one
//! ([`crate::ink_aids::straightened`]), and an arrow when its simplified path is one long shaft
//! with two short barbs at one end. Each works on points in one space (slide heights or pixels).

use egui::{Pos2, Rect, Vec2, pos2, vec2};

use crate::ink_aids::{distance_to_segment, straightened};

/// The share of a stroke's length within which its ends meet for it to be closed.
pub(crate) const CLOSE_SHARE: f32 = 0.15;

/// The simplification tolerance as a share of the stroke box's diagonal.
pub(crate) const SIMPLIFY_SHARE: f32 = 0.06;

/// The turn, in degrees, past which a vertex of the simplified stroke is a corner.
pub(crate) const CORNER_TURN: f32 = 35.0;

/// The angle, in degrees, within which every side of a quadrilateral lies along an axis for it
/// to become an axis-aligned rectangle.
pub(crate) const AXIS_SLACK: f32 = 10.0;

/// The mean distance of the points from the fitted ellipse, as a share of its smaller radius,
/// within which a round stroke is that ellipse.
pub(crate) const ROUND_SLACK: f32 = 0.18;

/// The longest a barb may be against the shaft.
const BARB_SHARE: f32 = 0.45;

/// How many points an ellipse is written with.
const ELLIPSE_POINTS: usize = 64;

/// The shape a stroke was recognised as.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Shape {
    Line([Pos2; 2]),
    /// The shaft from its tail to its tip, and the head from one barb's end through the tip to
    /// the other's.
    Arrow {
        shaft: [Pos2; 2],
        head: [Pos2; 3],
    },
    Triangle([Pos2; 3]),
    /// Four corners in drawing order; an axis-aligned rectangle when squared.
    Quad([Pos2; 4]),
    Ellipse(Rect),
}

impl Shape {
    /// The strokes the shape is written as, each a closed outline drawn through its first point
    /// again, an open line, or the arrow's shaft and head.
    pub(crate) fn strokes(&self) -> Vec<Vec<Pos2>> {
        match self {
            Shape::Line(ends) => vec![ends.to_vec()],
            Shape::Arrow { shaft, head } => vec![shaft.to_vec(), head.to_vec()],
            Shape::Triangle(c) => vec![vec![c[0], c[1], c[2], c[0]]],
            Shape::Quad(c) => vec![vec![c[0], c[1], c[2], c[3], c[0]]],
            Shape::Ellipse(r) => {
                let (centre, radii) = (r.center(), r.size() / 2.0);
                let mut points: Vec<Pos2> = (0..ELLIPSE_POINTS)
                    .map(|i| {
                        let t = std::f32::consts::TAU * i as f32 / ELLIPSE_POINTS as f32;
                        pos2(
                            centre.x + radii.x * libm::cosf(t),
                            centre.y + radii.y * libm::sinf(t),
                        )
                    })
                    .collect();
                // Closed through its first point again.
                points.push(points[0]);
                vec![points]
            }
        }
    }
}

/// The shape `points` were drawn near, or `None` when they are none of them.
pub(crate) fn recognised(points: &[Pos2]) -> Option<Shape> {
    if points.len() < 3 {
        return None;
    }
    let length: f32 = points.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    if length <= f32::EPSILON {
        return None;
    }
    let (first, last) = (points[0], points[points.len() - 1]);
    if (last - first).length() > CLOSE_SHARE * length {
        if let Some(ends) = straightened(points) {
            return Some(Shape::Line(ends));
        }
        return arrow(points);
    }
    let bounds = Rect::from_points(points);
    let diagonal = bounds.size().length();
    if diagonal <= f32::EPSILON {
        return None;
    }
    let simple = simplified(points, SIMPLIFY_SHARE * diagonal);
    let corners = closed_corners(&simple);
    match corners.len() {
        3 => Some(Shape::Triangle([corners[0], corners[1], corners[2]])),
        4 => Some(quad([corners[0], corners[1], corners[2], corners[3]])),
        _ if round(points, bounds) => Some(Shape::Ellipse(bounds)),
        _ => None,
    }
}

/// The four corners, squared to the box around them when every side lies along an axis.
fn quad(c: [Pos2; 4]) -> Shape {
    let along_axis = (0..4).all(|i| {
        let d = c[(i + 1) % 4] - c[i];
        let angle = libm::atan2f(d.y, d.x).to_degrees().rem_euclid(90.0);
        angle <= AXIS_SLACK || angle >= 90.0 - AXIS_SLACK
    });
    if !along_axis {
        return Shape::Quad(c);
    }
    let r = Rect::from_points(&c);
    Shape::Quad([
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ])
}

/// Whether `points` stand near the ellipse fitted to `bounds`: their mean distance from it within
/// [`ROUND_SLACK`] of its smaller radius.
fn round(points: &[Pos2], bounds: Rect) -> bool {
    let (centre, radii) = (bounds.center(), bounds.size() / 2.0);
    let smaller = radii.x.min(radii.y);
    if smaller <= f32::EPSILON {
        return false;
    }
    let mean = points
        .iter()
        .map(|p| {
            let d = *p - centre;
            let along = vec2(d.x / radii.x, d.y / radii.y).length();
            // Distance along the ray from the centre to the ellipse, in the point's units.
            (along - 1.0).abs() * d.length() / along.max(f32::EPSILON)
        })
        .sum::<f32>()
        / points.len() as f32;
    mean <= ROUND_SLACK * smaller
}

/// An arrow: a simplified path whose longest segment is the shaft and whose other vertices all
/// stand near one end of it, two of them making barbs that turn back along the shaft.
fn arrow(points: &[Pos2]) -> Option<Shape> {
    let bounds = Rect::from_points(points);
    let simple = simplified(points, SIMPLIFY_SHARE * bounds.size().length());
    if !(4..=6).contains(&simple.len()) {
        return None;
    }
    let (at, shaft_len) = simple
        .windows(2)
        .enumerate()
        .map(|(i, w)| (i, (w[1] - w[0]).length()))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    let (a, b) = (simple[at], simple[at + 1]);
    // The tip is the shaft's end the other vertices gather around.
    let rest: Vec<Pos2> = simple
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != at && *i != at + 1)
        .map(|(_, p)| *p)
        .collect();
    let near = |end: Pos2| {
        rest.iter()
            .all(|p| (*p - end).length() <= BARB_SHARE * shaft_len)
    };
    let (tail, tip) = match (near(a), near(b)) {
        (_, true) => (a, b),
        (true, false) => (b, a),
        _ => return None,
    };
    let back = (tail - tip).normalized();
    let mut barbs: Vec<(f32, Pos2)> = rest
        .iter()
        .filter(|p| (**p - tip).length() > 0.08 * shaft_len)
        .map(|p| {
            let d = (*p - tip).normalized();
            let cross = back.x * d.y - back.y * d.x;
            (cross, *p)
        })
        .filter(|(_, p)| {
            let angle = turn(back, (*p - tip).normalized());
            (10.0..=80.0).contains(&angle)
        })
        .collect();
    let left = barbs.iter().position(|(c, _)| *c < 0.0)?;
    let left = barbs.swap_remove(left).1;
    let right = barbs.iter().find(|(c, _)| *c > 0.0)?.1;
    Some(Shape::Arrow {
        shaft: [tail, tip],
        head: [left, tip, right],
    })
}

/// The vertices of a closed simplified path where it turns by more than [`CORNER_TURN`], the
/// path's start and end counted as one vertex.
fn closed_corners(simple: &[Pos2]) -> Vec<Pos2> {
    let mut ring: Vec<Pos2> = simple.to_vec();
    if ring.len() > 2 && (ring[0] - ring[ring.len() - 1]).length() < f32::EPSILON * 16.0 {
        ring.pop();
    } else if ring.len() > 2 {
        // The ends meet only nearly: the vertex between them is their middle.
        let end = ring.pop().unwrap_or_default();
        ring[0] = ring[0] + (end - ring[0]) / 2.0;
    }
    let n = ring.len();
    if n < 3 {
        return Vec::new();
    }
    (0..n)
        .filter(|&i| {
            let (prev, here, next) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            let (u, v) = (here - prev, next - here);
            if u.length() <= f32::EPSILON || v.length() <= f32::EPSILON {
                return false;
            }
            turn(u, v) > CORNER_TURN
        })
        .map(|i| ring[i])
        .collect()
}

/// The angle between the directions `u` and `v`, in degrees, 0 to 180.
fn turn(u: Vec2, v: Vec2) -> f32 {
    let cross = u.x * v.y - u.y * v.x;
    libm::atan2f(cross, u.dot(v)).abs().to_degrees()
}

/// `points` simplified by Ramer-Douglas-Peucker with tolerance `epsilon`: the ends kept, and
/// every point standing farther than `epsilon` off the line of its span.
fn simplified(points: &[Pos2], epsilon: f32) -> Vec<Pos2> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut spans = vec![(0, points.len() - 1)];
    while let Some((from, to)) = spans.pop() {
        if to <= from + 1 {
            continue;
        }
        let (a, b) = (points[from], points[to]);
        let (far, off) = (from + 1..to)
            .map(|i| (i, distance_to_segment(points[i], a, b)))
            .max_by(|x, y| x.1.total_cmp(&y.1))
            .unwrap_or((from, 0.0));
        if off > epsilon {
            keep[far] = true;
            spans.push((from, far));
            spans.push((far, to));
        }
    }
    points
        .iter()
        .zip(keep)
        .filter_map(|(p, k)| k.then_some(*p))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `steps + 1` points evenly from `from` to `to`.
    fn along(from: Pos2, to: Pos2, steps: usize) -> Vec<Pos2> {
        (0..=steps)
            .map(|i| from + (to - from) * (i as f32 / steps as f32))
            .collect()
    }

    fn path(corners: &[Pos2]) -> Vec<Pos2> {
        let mut out = Vec::new();
        for w in corners.windows(2) {
            let mut leg = along(w[0], w[1], 12);
            if !out.is_empty() {
                leg.remove(0);
            }
            out.extend(leg);
        }
        out
    }

    fn wobble(points: Vec<Pos2>, by: f32) -> Vec<Pos2> {
        points
            .into_iter()
            .enumerate()
            .map(|(i, p)| p + Vec2::splat(if i % 2 == 0 { by } else { -by }))
            .collect()
    }

    #[test]
    fn a_rough_box_becomes_an_axis_aligned_rectangle() {
        let corners = [
            pos2(0.0, 0.0),
            pos2(100.0, 3.0),
            pos2(98.0, 60.0),
            pos2(2.0, 58.0),
            pos2(4.0, 2.0),
        ];
        let Some(Shape::Quad(c)) = recognised(&wobble(path(&corners), 0.8)) else {
            panic!("a rectangle");
        };
        assert_eq!(c[0].x, c[3].x);
        assert_eq!(c[0].y, c[1].y);
        assert_eq!(c[1].x, c[2].x);
    }

    #[test]
    fn a_turned_quadrilateral_keeps_its_corners() {
        let corners = [
            pos2(50.0, 0.0),
            pos2(100.0, 50.0),
            pos2(50.0, 100.0),
            pos2(0.0, 50.0),
            pos2(49.0, 2.0),
        ];
        assert!(matches!(recognised(&path(&corners)), Some(Shape::Quad(c)) if c[0].x > 40.0));
    }

    #[test]
    fn three_corners_make_a_triangle() {
        let corners = [
            pos2(0.0, 100.0),
            pos2(50.0, 0.0),
            pos2(100.0, 100.0),
            pos2(3.0, 98.0),
        ];
        assert!(matches!(
            recognised(&wobble(path(&corners), 0.5)),
            Some(Shape::Triangle(_))
        ));
    }

    #[test]
    fn a_round_stroke_becomes_the_ellipse_of_its_box() {
        let points: Vec<Pos2> = (0..=60)
            .map(|i| {
                let t = std::f32::consts::TAU * i as f32 / 60.0 * 0.97;
                let r = 1.0 + 0.04 * libm::sinf(5.0 * t);
                pos2(
                    50.0 + 80.0 * r * libm::cosf(t),
                    40.0 + 40.0 * r * libm::sinf(t),
                )
            })
            .collect();
        let Some(Shape::Ellipse(r)) = recognised(&points) else {
            panic!("an ellipse");
        };
        assert!((r.width() / r.height() - 2.0).abs() < 0.2, "{r:?}");
        let written = &Shape::Ellipse(r).strokes()[0];
        assert_eq!(written.first(), written.last());
    }

    #[test]
    fn a_shaft_with_two_barbs_becomes_an_arrow() {
        let stroke = path(&[
            pos2(0.0, 50.0),
            pos2(200.0, 50.0),
            pos2(170.0, 30.0),
            pos2(200.0, 50.0),
            pos2(170.0, 72.0),
        ]);
        let Some(Shape::Arrow { shaft, head }) = recognised(&stroke) else {
            panic!("an arrow");
        };
        assert_eq!(shaft, [pos2(0.0, 50.0), pos2(200.0, 50.0)]);
        assert_eq!(head[1], pos2(200.0, 50.0));
        // One barb on each side of the shaft.
        assert!((head[0].y - 50.0) * (head[2].y - 50.0) < 0.0, "{head:?}");
    }

    #[test]
    fn a_nearly_straight_open_stroke_is_a_line_and_a_scribble_is_nothing() {
        let line = wobble(along(pos2(0.0, 0.0), pos2(100.0, 10.0), 20), 0.6);
        assert!(matches!(recognised(&line), Some(Shape::Line(_))));
        let scribble = path(&[
            pos2(0.0, 0.0),
            pos2(40.0, 60.0),
            pos2(60.0, 5.0),
            pos2(90.0, 70.0),
            pos2(120.0, 0.0),
            pos2(150.0, 65.0),
        ]);
        assert_eq!(recognised(&scribble), None);
    }
}
