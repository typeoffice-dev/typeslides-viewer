//! Smart guides (「스마트 가이드」): while elements are moved, an edge or the middle of what
//! moves that comes within [`REACH`] screen points of an edge or the middle of another element
//! on the slide, or of the slide itself, is pulled onto it, and a line is drawn along every
//! edge or middle the two then share. PowerPoint 16.114 behaves so (measured): the nearest of
//! the left, middle and right (top, middle and bottom) stops wins on each axis, and the line
//! runs across both boxes and [`OVERHANG`] screen points past them.

use super::Rect;

/// How near, in screen points, an edge or a middle is pulled onto another's: PowerPoint 16.114
/// pulled from 6 screen points at 66 % and at 118 % alike, so the reach is a screen distance,
/// not a slide one; past 7 it pulled now and then, the slide's middle from as far as 10
/// (measured).
pub const REACH: f64 = 6.5;

/// How far, in screen points, a smart guide runs past the boxes it joins.
pub const OVERHANG: f64 = 10.0;

/// A smart guide drawn while a move is dragged: a line across the slide at `at` slide px from
/// its top (`horizontal`) or its left, from `from` to `to` slide px along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmartLine {
    pub horizontal: bool,
    pub at: f64,
    pub from: f64,
    pub to: f64,
}

/// The three stops of a box along one axis: its low edge, its middle and its high edge.
fn stops(low: f64, length: f64) -> [f64; 3] {
    [low, low + length / 2.0, low + length]
}

/// The pull along one axis: the shift that puts the nearest stop of `moving` on a stop of one
/// of `targets`, when one comes within `reach`.
fn pull(moving: [f64; 3], targets: &[[f64; 3]], reach: f64) -> Option<f64> {
    let mut best: Option<f64> = None;
    for t in targets {
        for m in moving {
            for s in t {
                let d = s - m;
                if d.abs() <= reach && best.is_none_or(|b| d.abs() < b.abs()) {
                    best = Some(d);
                }
            }
        }
    }
    best
}

/// Where `moving` (the box of what is moved, at the pointer's place) lands among `others` (the
/// boxes of the elements not moved) on a slide of `size` slide px, shown at `scale` screen
/// points a slide px: the shift that pulls it onto the nearest edge or middle on each axis, and
/// the lines drawn for the edges and middles it then shares.
#[must_use]
pub fn aligned(
    moving: Rect,
    others: &[Rect],
    size: (f64, f64),
    scale: f64,
) -> ((f64, f64), Vec<SmartLine>) {
    if scale <= 0.0 || !scale.is_finite() {
        return ((0.0, 0.0), Vec::new());
    }
    let slide = Rect::new(0.0, 0.0, size.0, size.1);
    let boxes: Vec<Rect> = others.iter().copied().chain([slide]).collect();
    let xs: Vec<[f64; 3]> = boxes.iter().map(|b| stops(b.x, b.width)).collect();
    let ys: Vec<[f64; 3]> = boxes.iter().map(|b| stops(b.y, b.height)).collect();
    let reach = REACH / scale;
    let dx = pull(stops(moving.x, moving.width), &xs, reach).unwrap_or(0.0);
    let dy = pull(stops(moving.y, moving.height), &ys, reach).unwrap_or(0.0);
    let landed = Rect::new(moving.x + dx, moving.y + dy, moving.width, moving.height);
    let past = OVERHANG / scale;
    let mut lines = Vec::new();
    for horizontal in [false, true] {
        let own = match horizontal {
            false => stops(landed.x, landed.width),
            true => stops(landed.y, landed.height),
        };
        for at in own {
            let joined: Vec<&Rect> = boxes
                .iter()
                .filter(|b| {
                    let s = match horizontal {
                        false => stops(b.x, b.width),
                        true => stops(b.y, b.height),
                    };
                    s.iter().any(|v| (v - at).abs() < EPSILON)
                })
                .collect();
            if joined.is_empty() {
                continue;
            }
            let (low, high) = joined.iter().fold(
                match horizontal {
                    false => (landed.y, landed.bottom()),
                    true => (landed.x, landed.right()),
                },
                |(lo, hi), b| match horizontal {
                    false => (lo.min(b.y), hi.max(b.bottom())),
                    true => (lo.min(b.x), hi.max(b.right())),
                },
            );
            lines.push(SmartLine {
                horizontal,
                at,
                from: low - past,
                to: high + past,
            });
        }
    }
    ((dx, dy), lines)
}

/// How near two stops are taken as one.
const EPSILON: f64 = 1e-6;

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (f64, f64) = (1280.0, 720.0);

    #[test]
    fn a_top_within_reach_is_pulled_onto_the_others_and_a_line_joins_them() {
        // The readings' boxes in slide px (a point is four thirds of a px) at 1.178 screen
        // points a point.
        let scale = 1.178 * 0.75;
        let b = Rect::new(533.3, 400.0, 133.3, 66.7);
        let a = Rect::new(133.7, 400.0 + 4.0 / scale, 160.7, 80.7);
        let ((dx, dy), lines) = aligned(a, &[b], SIZE, scale);
        assert_eq!(dx, 0.0);
        assert!((dy + 4.0 / scale).abs() < 1e-9);
        let top = lines.iter().find(|l| l.horizontal).unwrap();
        assert_eq!(top.at, 400.0);
        assert!((top.from - (133.7 - OVERHANG / scale)).abs() < 1e-9);
        assert!((top.to - (666.6 + OVERHANG / scale)).abs() < 1e-9);
    }

    #[test]
    fn a_stop_past_reach_is_left_where_the_pointer_put_it() {
        let scale = 1.0;
        let b = Rect::new(500.0, 400.0, 100.0, 50.0);
        let a = Rect::new(100.0, 400.0 + REACH + 1.0, 100.0, 50.0);
        let ((dx, dy), lines) = aligned(a, &[b], SIZE, scale);
        assert_eq!((dx, dy), (0.0, 0.0));
        assert!(lines.is_empty());
    }

    #[test]
    fn the_nearest_stop_wins_and_the_slides_middle_counts() {
        let scale = 1.0;
        let a = Rect::new(640.0 - 50.0 + 3.0, 100.0, 100.0, 40.0);
        let ((dx, _), lines) = aligned(a, &[], SIZE, scale);
        assert_eq!(dx, -3.0);
        let middle = lines.iter().find(|l| !l.horizontal).unwrap();
        assert_eq!(middle.at, 640.0);
        assert_eq!((middle.from, middle.to), (-OVERHANG, 720.0 + OVERHANG));
    }
}
