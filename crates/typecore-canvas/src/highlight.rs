//! The marks a caller puts on a slide ([`Highlight`]): an axis-aligned box or a turned
//! quadrilateral in slide px, with rounded corners, filled and outlined in the caller's colours.

use egui::layers::ShapeIdx;
use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, vec2};
use slideglance_draw::{Point, Rect as SlideRect};

/// The rounding of a mark whose radius is not given, in screen points.
const DEFAULT_ROUNDING: f32 = 2.0;

/// How many straight pieces a quarter turn of a rounded corner is drawn with, at most.
const ARC_PIECES: usize = 8;

/// Where a mark stands on the slide, in slide px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HighlightArea {
    /// A box with its sides along the slide's.
    Box(SlideRect),
    /// Four corners in order around the area (either way round), such as a turned element's
    /// box (`DrawnSlide::element`'s corners). A quadrilateral that is not convex is
    /// drawn as the convex polygon its corners' order makes.
    Quad([Point; 4]),
}

/// A mark the caller puts on the slide, filled and outlined in the caller's colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Highlight {
    pub area: HighlightArea,
    /// The radius of its corners in slide px, so they scale with the slide; `None` rounds them
    /// by 2 screen points at any zoom.
    pub radius: Option<f64>,
    /// What fills it.
    pub fill: Color32,
    /// The outline drawn outside it, if any.
    pub stroke: Option<Stroke>,
}

/// A place in the canvas's paint list, above the slide and its highlights and under the
/// selection and its handles, where the caller paints marks of its own over an element: what
/// it paints there never covers a handle.
#[derive(Clone)]
pub struct MarkSlot {
    painter: Painter,
    at: ShapeIdx,
}

impl MarkSlot {
    /// The place `at` in `painter`'s paint list, which the canvas reserved for the caller's
    /// marks.
    pub fn new(painter: Painter, at: ShapeIdx) -> Self {
        MarkSlot { painter, at }
    }

    /// Paints `shapes`, in screen points, in the place, clipped to the canvas.
    pub fn paint(&self, shapes: Vec<Shape>) {
        self.painter.set(self.at, Shape::Vec(shapes));
    }
}

impl Highlight {
    /// The box `rect` filled with `fill`, unoutlined, its corners rounded by 2 screen points.
    #[must_use]
    pub fn boxed(rect: SlideRect, fill: Color32) -> Self {
        Highlight {
            area: HighlightArea::Box(rect),
            radius: None,
            fill,
            stroke: None,
        }
    }

    /// The quadrilateral through `corners` filled with `fill`, unoutlined, its corners rounded
    /// by 2 screen points.
    #[must_use]
    pub fn quad(corners: [Point; 4], fill: Color32) -> Self {
        Highlight {
            area: HighlightArea::Quad(corners),
            radius: None,
            fill,
            stroke: None,
        }
    }

    /// The mark with its corners rounded by `radius` slide px.
    #[must_use]
    pub fn radius(mut self, radius: f64) -> Self {
        self.radius = Some(radius);
        self
    }

    /// The mark outlined outside by `stroke`.
    #[must_use]
    pub fn stroke(mut self, stroke: Stroke) -> Self {
        self.stroke = Some(stroke);
        self
    }

    /// Paints the mark on `painter`, a slide point placed by `to_screen` on a slide drawn at
    /// `scale` screen points a slide px.
    pub fn paint(&self, painter: &Painter, to_screen: impl Fn(f64, f64) -> Pos2, scale: f32) {
        let rounding = self
            .radius
            .map_or(DEFAULT_ROUNDING, |r| (r as f32 * scale).max(0.0));
        match self.area {
            HighlightArea::Box(r) => {
                let rect =
                    Rect::from_two_pos(to_screen(r.x, r.y), to_screen(r.right(), r.bottom()));
                let corner = CornerRadius::from(rounding);
                painter.rect_filled(rect, corner, self.fill);
                if let Some(stroke) = self.stroke {
                    painter.rect_stroke(rect, corner, stroke, StrokeKind::Outside);
                }
            }
            HighlightArea::Quad(corners) => {
                let q = corners.map(|p| to_screen(p.x, p.y));
                painter.add(Shape::convex_polygon(
                    rounded(q, rounding, 0.0),
                    self.fill,
                    Stroke::NONE,
                ));
                if let Some(stroke) = self.stroke {
                    let outline = rounded(q, rounding, stroke.width / 2.0);
                    painter.add(Shape::closed_line(outline, stroke));
                }
            }
        }
    }
}

/// The outline of the convex quadrilateral `q` with its corners rounded by `radius`, moved
/// `out` outwards: the quadrilateral drawn `radius` inside its sides, grown by `radius + out`.
/// A radius past half the shorter side is held to it.
fn rounded(q: [Pos2; 4], radius: f32, out: f32) -> Vec<Pos2> {
    // Twice the signed area: positive where the corners run clockwise on the screen (y down).
    let turn: f32 = (0..4)
        .map(|i| {
            let (a, b) = (q[i], q[(i + 1) % 4]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    let side = |i: usize| q[(i + 1) % 4] - q[i];
    let shortest = (0..4).map(|i| side(i).length()).fold(f32::MAX, f32::min);
    let radius = radius.clamp(0.0, shortest / 2.0);
    // The outward normal of each side.
    let normal = |i: usize| {
        let d = side(i).normalized();
        match turn >= 0.0 {
            true => vec2(d.y, -d.x),
            false => vec2(-d.y, d.x),
        }
    };
    let mut points = Vec::new();
    for (i, &corner) in q.iter().enumerate() {
        let before = (i + 3) % 4;
        let (n0, n1) = (normal(before), normal(i));
        // The corner moved inwards by `radius` along both sides' normals: where the two sides
        // drawn `radius` inside meet.
        let bisector = n0 + n1;
        let cos = n0.dot(bisector.normalized()).max(1e-3);
        let centre = corner - bisector.normalized() * (radius / cos);
        let reach = radius + out;
        if reach <= 0.0 {
            points.push(centre);
            continue;
        }
        let (a0, a1) = (libm::atan2f(n0.y, n0.x), libm::atan2f(n1.y, n1.x));
        let mut sweep = a1 - a0;
        while sweep > std::f32::consts::PI {
            sweep -= std::f32::consts::TAU;
        }
        while sweep < -std::f32::consts::PI {
            sweep += std::f32::consts::TAU;
        }
        let pieces = ((sweep.abs() / std::f32::consts::FRAC_PI_2) * ARC_PIECES as f32)
            .ceil()
            .max(1.0) as usize;
        for k in 0..=pieces {
            let a = a0 + sweep * k as f32 / pieces as f32;
            let (sin, cos) = libm::sincosf(a);
            points.push(centre + vec2(cos, sin) * reach);
        }
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sharp_quad_keeps_its_corners() {
        let q = [
            Pos2::new(0.0, 0.0),
            Pos2::new(10.0, 0.0),
            Pos2::new(10.0, 5.0),
            Pos2::new(0.0, 5.0),
        ];
        assert_eq!(rounded(q, 0.0, 0.0), q.to_vec());
    }

    #[test]
    fn rounded_quad_stays_within_its_corners_and_reaches_its_sides() {
        // A square turned 45 degrees, its corners on the axes, counter-clockwise.
        let q = [
            Pos2::new(0.0, -10.0),
            Pos2::new(-10.0, 0.0),
            Pos2::new(0.0, 10.0),
            Pos2::new(10.0, 0.0),
        ];
        let outline = rounded(q, 2.0, 0.0);
        let farthest = outline
            .iter()
            .map(|p| p.x.abs() + p.y.abs())
            .fold(0.0, f32::max);
        // Every point lies on or inside the square (|x| + |y| <= 10) and the sides are reached.
        assert!(farthest <= 10.0 + 1e-3, "{farthest}");
        assert!(farthest >= 10.0 - 1e-3, "{farthest}");
        let nearest_corner = outline
            .iter()
            .map(|p| (p.x.abs() + p.y.abs(), p.x.abs().max(p.y.abs())))
            .map(|(_, m)| m)
            .fold(0.0, f32::max);
        assert!(
            nearest_corner < 10.0 - 0.5,
            "the corners are cut: {nearest_corner}"
        );
    }

    #[test]
    fn outline_moved_out_lies_outside_by_its_offset() {
        let q = [
            Pos2::new(0.0, 0.0),
            Pos2::new(10.0, 0.0),
            Pos2::new(10.0, 10.0),
            Pos2::new(0.0, 10.0),
        ];
        let outline = rounded(q, 0.0, 1.0);
        let min_x = outline.iter().map(|p| p.x).fold(f32::MAX, f32::min);
        let max_y = outline.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!((min_x + 1.0).abs() < 1e-3 && (max_y - 11.0).abs() < 1e-3);
    }
}
