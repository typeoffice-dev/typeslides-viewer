//! Moving, sizing and lassoing ink (viewer.md 「잉크 편집」): a drag inside the picked strokes'
//! box moves them, a drag from one of its corners sizes them about the opposite corner keeping
//! their proportions, and in the show's 「잉크 선택」 a drag from where no stroke stands draws a
//! lasso that picks every stroke more than half of whose points it holds. Everything here is in
//! screen points; the caller maps the move it answers onto the strokes' own space.

use std::cell::Cell;

use egui::{Pos2, Rect, Vec2};

use crate::ink_segments::bounds_of;

/// How near a corner of the picked box a press takes its handle, in screen points.
pub(crate) const HANDLE_REACH: f32 = 8.0;

/// The most points a lasso keeps.
const LASSO_LIMIT: usize = 4096;

/// What a drag over picked ink does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SelectDrag {
    /// Moves the picked strokes from where it started.
    Move { from: Pos2 },
    /// Sizes them about `anchor`, the corner opposite the handle it started on.
    Resize { anchor: Pos2, from: Pos2 },
    /// Draws a lasso through these points.
    Lasso(Vec<Pos2>),
}

/// A drag under way: what it does and where its pointer stands.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dragging {
    pub(crate) drag: SelectDrag,
    pub(crate) to: Pos2,
}

/// How far a press may go and still be a click, in points.
const CLICK_REACH: f32 = 6.0;

/// The drag a press at `at` starts over the picked box `picked`: a handle sizes, the inside
/// moves, and elsewhere a lasso when `lasso` allows one.
pub(crate) fn start(at: Pos2, picked: Option<Rect>, lasso: bool) -> Option<SelectDrag> {
    if let Some(r) = picked {
        let corners = [
            (r.left_top(), r.right_bottom()),
            (r.right_top(), r.left_bottom()),
            (r.left_bottom(), r.right_top()),
            (r.right_bottom(), r.left_top()),
        ];
        if let Some((_, anchor)) = corners
            .iter()
            .find(|(c, _)| (*c - at).length() <= HANDLE_REACH)
        {
            return Some(SelectDrag::Resize {
                anchor: *anchor,
                from: at,
            });
        }
        if r.contains(at) {
            return Some(SelectDrag::Move { from: at });
        }
    }
    lasso.then(|| SelectDrag::Lasso(vec![at]))
}

impl Dragging {
    /// The pointer moved to `at`.
    pub(crate) fn to(&mut self, at: Pos2) {
        self.to = at;
        if let SelectDrag::Lasso(points) = &mut self.drag
            && points.len() < LASSO_LIMIT
            && points.last() != Some(&at)
        {
            points.push(at);
        }
    }

    /// How much a resize scales, both axes alike: how far the pointer stands from the anchor
    /// along the diagonal the drag started on, over how far the drag started.
    fn scale(anchor: Pos2, from: Pos2, to: Pos2) -> f32 {
        let start = from - anchor;
        let length = start.length_sq();
        if length <= f32::EPSILON {
            return 1.0;
        }
        ((to - anchor).dot(start) / length).max(0.05)
    }

    /// Where a point at `p` goes once the drag ends: moved, or scaled about the anchor; a lasso
    /// moves nothing.
    pub(crate) fn map(&self, p: Pos2) -> Pos2 {
        match &self.drag {
            SelectDrag::Move { from } => p + (self.to - *from),
            SelectDrag::Resize { anchor, from } => {
                *anchor + (p - *anchor) * Self::scale(*anchor, *from, self.to)
            }
            SelectDrag::Lasso(_) => p,
        }
    }

    /// The picked box `picked` where the drag would leave it.
    pub(crate) fn preview(&self, picked: Rect) -> Rect {
        Rect::from_two_pos(self.map(picked.min), self.map(picked.max))
    }

    /// The lasso drawn so far.
    pub(crate) fn lasso(&self) -> &[Pos2] {
        match &self.drag {
            SelectDrag::Lasso(points) => points,
            _ => &[],
        }
    }

    /// Whether the press went anywhere: one that did not is a click, whatever tool it began.
    pub(crate) fn travelled(&self) -> bool {
        match &self.drag {
            SelectDrag::Lasso(points) => points
                .first()
                .is_some_and(|first| points.iter().any(|p| (*p - *first).length() > CLICK_REACH)),
            _ => self.moves(),
        }
    }

    /// Whether the drag moves the strokes: it went somewhere.
    pub(crate) fn moves(&self) -> bool {
        match &self.drag {
            SelectDrag::Move { from } => (self.to - *from) != Vec2::ZERO,
            SelectDrag::Resize { anchor, from } => {
                (Self::scale(*anchor, *from, self.to) - 1.0).abs() > f32::EPSILON
            }
            SelectDrag::Lasso(_) => false,
        }
    }
}

/// A lasso as a polygon read quickly: its edges are listed by the bands of height they span, so
/// a point is tested against the few edges at its height, not every edge of the ring.
#[derive(Debug)]
pub(crate) struct Lasso {
    ring: Vec<Pos2>,
    bounds: Rect,
    bands: Vec<Vec<usize>>,
    /// How many edges were tested against a point so far.
    tested: Cell<u64>,
}

impl Lasso {
    /// The lasso through `ring`; `None` for fewer than three points or points that are not
    /// finite.
    pub(crate) fn new(ring: &[Pos2]) -> Option<Lasso> {
        if ring.len() < 3 || ring.iter().any(|p| !(p.x.is_finite() && p.y.is_finite())) {
            return None;
        }
        let bounds = bounds_of(ring);
        let mut lasso = Lasso {
            ring: ring.to_vec(),
            bounds,
            bands: vec![Vec::new(); ring.len()],
            tested: Cell::new(0),
        };
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + ring.len() - 1) % ring.len()]);
            let (from, to) = (lasso.band(a.y.min(b.y)), lasso.band(a.y.max(b.y)));
            for band in from..=to {
                lasso.bands[band].push(i);
            }
        }
        Some(lasso)
    }

    /// The band the height `y` lies in.
    fn band(&self, y: f32) -> usize {
        let height = self.bounds.height();
        if height <= 0.0 {
            return 0;
        }
        let share = ((y - self.bounds.min.y) / height).clamp(0.0, 1.0);
        ((share * self.bands.len() as f32) as usize).min(self.bands.len() - 1)
    }

    /// Whether the lasso holds more than half of `points`.
    pub(crate) fn holds(&self, points: &[Pos2]) -> bool {
        let mut inside = 0;
        for (seen, p) in points.iter().enumerate() {
            if self.contains(*p) {
                inside += 1;
            }
            // Settled once the rest cannot change the answer.
            let left = points.len() - seen - 1;
            if inside * 2 > points.len() || (inside + left) * 2 <= points.len() {
                break;
            }
        }
        inside * 2 > points.len()
    }

    /// How many edges were tested against a point so far.
    #[cfg(test)]
    pub(crate) fn tested(&self) -> u64 {
        self.tested.get()
    }

    /// Whether `p` stands inside the polygon (even-odd rule).
    fn contains(&self, p: Pos2) -> bool {
        if !self.bounds.contains(p) {
            return false;
        }
        let edges = &self.bands[self.band(p.y)];
        self.tested.set(self.tested.get() + edges.len() as u64);
        let mut odd = false;
        for &i in edges {
            let (a, b) = (
                self.ring[i],
                self.ring[(i + self.ring.len() - 1) % self.ring.len()],
            );
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                odd = !odd;
            }
        }
        odd
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    const PICKED: Rect = Rect {
        min: Pos2 { x: 100.0, y: 100.0 },
        max: Pos2 { x: 200.0, y: 150.0 },
    };

    #[test]
    fn a_press_inside_moves_and_one_on_a_corner_sizes_about_the_opposite_one() {
        let mut d = Dragging {
            drag: start(pos2(150.0, 120.0), Some(PICKED), true).unwrap(),
            to: pos2(150.0, 120.0),
        };
        d.to(pos2(160.0, 110.0));
        assert_eq!(d.map(pos2(100.0, 100.0)), pos2(110.0, 90.0));
        assert!(d.moves());
        let mut r = Dragging {
            drag: start(pos2(203.0, 152.0), Some(PICKED), true).unwrap(),
            to: pos2(203.0, 152.0),
        };
        assert!(matches!(r.drag, SelectDrag::Resize { anchor, .. } if anchor == PICKED.min));
        r.to(pos2(306.0, 204.0));
        let after = r.preview(PICKED);
        assert_eq!(after.min, PICKED.min);
        assert!(
            (after.width() / after.height() - 2.0).abs() < 1e-3,
            "{after:?}"
        );
        assert!(after.width() > 190.0, "{after:?}");
    }

    #[test]
    fn a_press_elsewhere_lassos_only_where_allowed() {
        assert_eq!(start(pos2(10.0, 10.0), Some(PICKED), false), None);
        assert!(matches!(
            start(pos2(10.0, 10.0), None, true),
            Some(SelectDrag::Lasso(_))
        ));
    }

    #[test]
    fn a_lasso_takes_a_stroke_more_than_half_inside() {
        let lasso = [
            pos2(0.0, 0.0),
            pos2(100.0, 0.0),
            pos2(100.0, 100.0),
            pos2(0.0, 100.0),
        ];
        let mostly = [pos2(10.0, 10.0), pos2(50.0, 50.0), pos2(150.0, 50.0)];
        let barely = [pos2(90.0, 10.0), pos2(150.0, 50.0), pos2(170.0, 50.0)];
        let lasso = Lasso::new(&lasso).unwrap();
        assert!(lasso.holds(&mostly));
        assert!(!lasso.holds(&barely));
        assert!(Lasso::new(&[pos2(0.0, 0.0), pos2(1.0, 1.0)]).is_none());
    }

    /// The even-odd test of a point against every edge of the ring.
    fn inside_every_edge(p: Pos2, ring: &[Pos2]) -> bool {
        let mut odd = false;
        let mut j = ring.len() - 1;
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[j]);
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                odd = !odd;
            }
            j = i;
        }
        odd
    }

    /// A ring of `n` points winding about (500, 500) with a ragged radius.
    fn ragged_ring(n: usize) -> Vec<Pos2> {
        (0..n)
            .map(|i| {
                let angle = i as f32 / n as f32 * std::f32::consts::TAU;
                let radius = 300.0 + 80.0 * libm::sinf(angle * 7.0) + (i % 5) as f32 * 4.0;
                pos2(
                    500.0 + radius * libm::cosf(angle),
                    500.0 + radius * libm::sinf(angle),
                )
            })
            .collect()
    }

    #[test]
    fn a_lasso_holds_the_points_the_even_odd_rule_over_every_edge_holds() {
        let ring = ragged_ring(200);
        let lasso = Lasso::new(&ring).unwrap();
        for x in (0..1000).step_by(13) {
            for y in (0..1000).step_by(17) {
                let p = pos2(x as f32, y as f32);
                assert_eq!(lasso.contains(p), inside_every_edge(p, &ring), "{p:?}");
            }
        }
    }

    /// 500 strokes of 2,000 points against a lasso of 4,096 points: testing each point against
    /// every edge is 4,096,000,000 edge tests.
    #[test]
    fn a_lasso_of_four_thousand_points_over_a_million_points_tests_few_edges() {
        let lasso = Lasso::new(&ragged_ring(4096)).unwrap();
        let mut held = 0;
        for stroke in 0..500 {
            let points: Vec<Pos2> = (0..2000)
                .map(|k| pos2(k as f32 * 0.5, stroke as f32 * 2.0))
                .collect();
            held += usize::from(lasso.holds(&points));
        }
        assert!(held > 0);
        assert!(lasso.tested() < 40_000_000, "{}", lasso.tested());
    }
}
