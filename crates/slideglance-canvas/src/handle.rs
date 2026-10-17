//! The handles of a selected element's box, and the box a drag of one leaves.

use slideglance_draw::Rect;

/// A corner or side of a selected element's box that a drag resizes it by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl Handle {
    pub const ALL: [Handle; 8] = [
        Handle::TopLeft,
        Handle::Top,
        Handle::TopRight,
        Handle::Right,
        Handle::BottomRight,
        Handle::Bottom,
        Handle::BottomLeft,
        Handle::Left,
    ];

    /// Where the handle stands on `r`.
    #[must_use]
    pub fn point(self, r: Rect) -> (f64, f64) {
        let (cx, cy) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
        match self {
            Handle::TopLeft => (r.x, r.y),
            Handle::Top => (cx, r.y),
            Handle::TopRight => (r.right(), r.y),
            Handle::Right => (r.right(), cy),
            Handle::BottomRight => (r.right(), r.bottom()),
            Handle::Bottom => (cx, r.bottom()),
            Handle::BottomLeft => (r.x, r.bottom()),
            Handle::Left => (r.x, cy),
        }
    }

    /// `r` with this handle dragged by `(dx, dy)`; a side that would cross the opposite one
    /// stops on it.
    #[must_use]
    pub fn drag(self, r: Rect, dx: f64, dy: f64) -> Rect {
        let (mut left, mut top, mut right, mut bottom) = (r.x, r.y, r.right(), r.bottom());
        let (moves_left, moves_top, moves_right, moves_bottom) = match self {
            Handle::TopLeft => (true, true, false, false),
            Handle::Top => (false, true, false, false),
            Handle::TopRight => (false, true, true, false),
            Handle::Right => (false, false, true, false),
            Handle::BottomRight => (false, false, true, true),
            Handle::Bottom => (false, false, false, true),
            Handle::BottomLeft => (true, false, false, true),
            Handle::Left => (true, false, false, false),
        };
        if moves_left {
            left = (left + dx).min(right);
        }
        if moves_right {
            right = (right + dx).max(left);
        }
        if moves_top {
            top = (top + dy).min(bottom);
        }
        if moves_bottom {
            bottom = (bottom + dy).max(top);
        }
        Rect::new(left, top, right - left, bottom - top)
    }
}
