//! The hatching of a place whose picture is still being drawn (viewer.md 「치수」 빗금): a slide's
//! preview in the list and the sorter, and the presenter view's strip.

use std::f32::consts::SQRT_2;

use egui::{CornerRadius, Painter, Pos2, Rect, Stroke, pos2};

use crate::palette::colors_of;
use crate::tokens::preview;

/// Hatches `rect`: stripes of [`preview::PENDING_WIDTH`] in two greys at 135 degrees.
pub fn hatch(painter: &Painter, rect: Rect) {
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    painter.rect_filled(
        rect,
        CornerRadius::ZERO,
        colors_of(painter.ctx()).page_pending,
    );
    let stroke = Stroke::new(
        preview::PENDING_WIDTH,
        colors_of(painter.ctx()).page_pending_stripe,
    );
    for line in pending_stripes(rect) {
        painter.line_segment(line, stroke);
    }
}

/// The most stripes [`pending_stripes`] answers: a preview at the widest and tallest slide size
/// `p:sldSz` allows needs well under this many.
const MAX_STRIPES: usize = 4096;

/// The centre lines of the dark stripes [`hatch`] draws over `rect`, each to be clipped by the
/// rectangle, at most [`MAX_STRIPES`]; none for a rectangle whose corners are not finite or that
/// has no area.
fn pending_stripes(rect: Rect) -> Vec<[Pos2; 2]> {
    if !(rect.min.is_finite() && rect.max.is_finite())
        || rect.width() <= 0.0
        || rect.height() <= 0.0
    {
        return Vec::new();
    }
    let width = preview::PENDING_WIDTH;
    // Each dark stripe runs up and to the right, its centre line where x + y is the same; from
    // the top left corner a light stripe comes first, and the two repeat every two widths
    // measured across them (x + y grows by the square root of 2 a point across).
    let (from, to) = (rect.left() + rect.top(), rect.right() + rect.bottom());
    let mut out = Vec::new();
    let mut c = from + 1.5 * width * SQRT_2;
    while c - width * SQRT_2 < to && out.len() < MAX_STRIPES {
        // The line x + y = c across the rectangle's corners' span.
        out.push([
            pos2(c - rect.bottom() - width * 2.0, rect.bottom() + width * 2.0),
            pos2(c - rect.top() + width * 2.0, rect.top() - width * 2.0),
        ]);
        c += 2.0 * width * SQRT_2;
    }
    out
}

#[cfg(test)]
mod tests {
    //! The stripes of a place not drawn yet stay bounded whatever its size.

    use egui::{Rect, pos2, vec2};

    use super::{MAX_STRIPES, pending_stripes};

    #[test]
    fn the_stripes_cover_the_picture_and_stay_bounded() {
        let picture = Rect::from_min_size(pos2(10.0, 20.0), vec2(204.0, 114.75));
        let stripes = pending_stripes(picture);
        assert!(!stripes.is_empty());
        assert!(stripes.len() < 40, "{}", stripes.len());
    }

    #[test]
    fn a_picture_of_any_size_answers_at_most_the_cap() {
        for height in [1.0e4_f32, 1.0e9, f32::MAX / 4.0] {
            let picture = Rect::from_min_size(pos2(0.0, 0.0), vec2(204.0, height));
            assert!(pending_stripes(picture).len() <= MAX_STRIPES, "{height}");
        }
        for picture in [
            Rect::from_min_size(pos2(0.0, 0.0), vec2(204.0, f32::NAN)),
            Rect::from_min_size(pos2(f32::NAN, 0.0), vec2(204.0, 100.0)),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(204.0, f32::INFINITY)),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 100.0)),
        ] {
            assert!(pending_stripes(picture).is_empty(), "{picture:?}");
        }
    }
}
