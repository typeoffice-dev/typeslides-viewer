//! Moving, sizing and lassoing ink (viewer.md 「잉크 편집」): a drag inside the picked strokes'
//! box moves them, a drag from one of its corners sizes them about the opposite corner keeping
//! their proportions, and in the show's 「잉크 선택」 a drag from where no stroke stands draws a
//! lasso that picks every stroke more than half of whose points it holds. Everything here is in
//! screen points; the caller maps the move it answers onto the strokes' own space.

use egui::{Pos2, Rect, Vec2};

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

/// Whether the lasso through `lasso` holds more than half of `points`.
pub(crate) fn lassoed(points: &[Pos2], lasso: &[Pos2]) -> bool {
    if lasso.len() < 3 || points.is_empty() {
        return false;
    }
    let inside = points.iter().filter(|p| inside(**p, lasso)).count();
    inside * 2 > points.len()
}

/// Whether `p` stands inside the polygon `ring` (even-odd rule).
fn inside(p: Pos2, ring: &[Pos2]) -> bool {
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
        assert!(lassoed(&mostly, &lasso));
        assert!(!lassoed(&barely, &lasso));
    }
}
