//! The pen's aids, SlideGlance's own and not PowerPoint's (viewer.md 「펜 보조 기능」): a line
//! held straight and snapped to 45° steps, a stroke held still at its end made straight when it
//! nearly is, every stroke smoothed once, a highlighter stroke over words laid on their lines,
//! and the part of a stroke an eraser touches taken out. Each works on points in one space
//! (slide heights or slide pixels), so the show, the presenter view and the normal view share
//! them.

use egui::{Pos2, Rect, Vec2, pos2, vec2};

/// The share of a stroke's length its farthest point may stand off the line between its ends
/// for a held stroke to be made straight.
pub(crate) const STRAIGHT_TOLERANCE: f32 = 0.08;

/// How long a pointer stays still at a stroke's end before the stroke is made straight, in
/// seconds.
pub(crate) const HOLD_TO_STRAIGHTEN: f64 = 0.6;

/// The point a straight line from `from` toward `to` ends at: `to` projected on the nearest of
/// the eight directions 45° apart.
pub(crate) fn snapped(from: Pos2, to: Pos2) -> Pos2 {
    let d = to - from;
    if d == Vec2::ZERO {
        return to;
    }
    let step = std::f32::consts::FRAC_PI_4;
    let angle = (libm::atan2f(d.y, d.x) / step).round() * step;
    let dir = vec2(libm::cosf(angle), libm::sinf(angle));
    from + dir * d.dot(dir)
}

/// The line between the ends of `points` when the stroke nearly is one: its farthest point
/// stands within [`STRAIGHT_TOLERANCE`] of its length off that line. `None` for a stroke too
/// short to tell, or one that bends.
pub(crate) fn straightened(points: &[Pos2]) -> Option<[Pos2; 2]> {
    let (first, last) = (*points.first()?, *points.last()?);
    let chord = last - first;
    let length = chord.length();
    if points.len() < 3 || length <= f32::EPSILON {
        return None;
    }
    let normal = vec2(-chord.y, chord.x) / length;
    let off = points
        .iter()
        .map(|p| (*p - first).dot(normal).abs())
        .fold(0.0_f32, f32::max);
    (off <= STRAIGHT_TOLERANCE * length).then_some([first, last])
}

/// `points` smoothed once: each inner point is averaged with its neighbours (a quarter each, a
/// half itself); the ends stay where they are.
pub(crate) fn smoothed(points: &[Pos2]) -> Vec<Pos2> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(points.len());
    out.push(points[0]);
    for w in points.windows(3) {
        out.push(pos2(
            0.25 * w[0].x + 0.5 * w[1].x + 0.25 * w[2].x,
            0.25 * w[0].y + 0.5 * w[1].y + 0.25 * w[2].y,
        ));
    }
    out.push(points[points.len() - 1]);
    out
}

/// What is left of a stroke along `points` when an eraser at `at` reaching `reach` takes the
/// part it covers: the runs of the stroke outside its reach, each a stroke of its own. The
/// stroke is first cut into steps no longer than half the reach, so a step crossing the eraser
/// loses only what it covers. `None` when the eraser touches nothing.
pub(crate) fn erased(points: &[Pos2], at: Pos2, reach: f32) -> Option<Vec<Vec<Pos2>>> {
    if !points.iter().any(|p| p.distance(at) <= reach)
        && !points
            .windows(2)
            .any(|w| distance_to_segment(at, w[0], w[1]) <= reach)
    {
        return None;
    }
    let step = (reach / 2.0).max(f32::EPSILON);
    let mut fine: Vec<Pos2> = Vec::with_capacity(points.len());
    for (i, p) in points.iter().enumerate() {
        if i > 0 {
            let from = points[i - 1];
            let n = ((*p - from).length() / step).ceil() as usize;
            for k in 1..n {
                fine.push(from + (*p - from) * (k as f32 / n as f32));
            }
        }
        fine.push(*p);
    }
    let mut pieces: Vec<Vec<Pos2>> = Vec::new();
    let mut run: Vec<Pos2> = Vec::new();
    for p in fine {
        if p.distance(at) <= reach {
            if !run.is_empty() {
                pieces.push(std::mem::take(&mut run));
            }
        } else {
            run.push(p);
        }
    }
    if !run.is_empty() {
        pieces.push(run);
    }
    Some(pieces)
}

/// How far `at` lies from the segment `a` to `b`.
pub(crate) fn distance_to_segment(at: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let length = ab.length_sq();
    let t = if length > 0.0 {
        ((at - a).dot(ab) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    at.distance(a + ab * t)
}

/// Whether `at` lies within `reach` of the stroke along `points`.
pub(crate) fn touches(points: &[Pos2], at: Pos2, reach: f32) -> bool {
    match points {
        [] => false,
        [one] => one.distance(at) <= reach,
        _ => points
            .windows(2)
            .any(|w| distance_to_segment(at, w[0], w[1]) <= reach),
    }
}

/// The characters of one element's words a stroke passes over, by their place in its words.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Passed {
    pub(crate) key: String,
    pub(crate) from: usize,
    pub(crate) to: usize,
}

/// The element whose words a highlighter stroke along `points` passes over most, and the range
/// of them from the first to the last it touches: `chars` are each character's element key and
/// box, in each element's drawing order, in the space of `points`. `None` when the stroke
/// touches no character.
pub(crate) fn passed_words<'a>(
    points: &[Pos2],
    chars: impl IntoIterator<Item = (&'a str, Rect)>,
) -> Option<Passed> {
    let mut by_key: Vec<(String, usize, usize, usize)> = Vec::new();
    let mut index: Vec<(String, usize)> = Vec::new();
    for (key, rect) in chars {
        let place = match index.iter_mut().find(|(k, _)| k == key) {
            Some((_, n)) => {
                *n += 1;
                *n - 1
            }
            None => {
                index.push((key.to_owned(), 1));
                0
            }
        };
        if rect.width() <= 0.0 || !crosses(points, rect) {
            continue;
        }
        match by_key.iter_mut().find(|(k, ..)| k == key) {
            Some((_, from, to, n)) => {
                *from = (*from).min(place);
                *to = (*to).max(place + 1);
                *n += 1;
            }
            None => by_key.push((key.to_owned(), place, place + 1, 1)),
        }
    }
    by_key
        .into_iter()
        .max_by_key(|(_, _, _, n)| *n)
        .map(|(key, from, to, _)| Passed { key, from, to })
}

/// Whether the stroke along `points` enters `rect`.
fn crosses(points: &[Pos2], rect: Rect) -> bool {
    match points {
        [] => false,
        [one] => rect.contains(*one),
        _ => points.windows(2).any(|w| {
            rect.contains(w[0]) || rect.contains(w[1]) || segment_crosses(w[0], w[1], rect)
        }),
    }
}

/// Whether the segment `a` to `b` passes through `rect` (Liang-Barsky clipping).
fn segment_crosses(a: Pos2, b: Pos2, rect: Rect) -> bool {
    let d = b - a;
    let mut t0 = 0.0_f32;
    let mut t1 = 1.0_f32;
    for (p, q) in [
        (-d.x, a.x - rect.left()),
        (d.x, rect.right() - a.x),
        (-d.y, a.y - rect.top()),
        (d.y, rect.bottom() - a.y),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
            if t0 > t1 {
                return false;
            }
        }
    }
    true
}

/// The straight highlighter strokes that cover the line boxes `lines`: one along each line's
/// middle, from its left to its right edge.
pub(crate) fn line_strokes(lines: &[Rect]) -> Vec<[Pos2; 2]> {
    lines
        .iter()
        .filter(|r| r.width() > 0.0 && r.height() > 0.0)
        .map(|r| [pos2(r.left(), r.center().y), pos2(r.right(), r.center().y)])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_line_snaps_to_the_nearest_45_degree_direction() {
        let from = pos2(0.0, 0.0);
        assert_eq!(snapped(from, pos2(10.0, 1.0)), pos2(10.0, 0.0));
        let diagonal = snapped(from, pos2(10.0, 9.0));
        assert!((diagonal.x - diagonal.y).abs() < 1e-4, "{diagonal:?}");
        let up = snapped(from, pos2(0.5, -8.0));
        assert!(up.x.abs() < 1e-4 && (up.y + 8.0).abs() < 1e-4, "{up:?}");
        assert_eq!(snapped(from, from), from);
    }

    #[test]
    fn a_stroke_that_nearly_is_a_line_is_made_straight_and_a_bent_one_is_not() {
        let nearly = [pos2(0.0, 0.0), pos2(5.0, 0.3), pos2(10.0, 0.0)];
        assert_eq!(
            straightened(&nearly),
            Some([pos2(0.0, 0.0), pos2(10.0, 0.0)])
        );
        let bent = [pos2(0.0, 0.0), pos2(5.0, 3.0), pos2(10.0, 0.0)];
        assert_eq!(straightened(&bent), None);
        assert_eq!(straightened(&[pos2(0.0, 0.0), pos2(1.0, 0.0)]), None);
    }

    #[test]
    fn smoothing_keeps_the_ends_and_evens_a_jag() {
        let jag = [
            pos2(0.0, 0.0),
            pos2(1.0, 4.0),
            pos2(2.0, 0.0),
            pos2(3.0, 0.0),
        ];
        let out = smoothed(&jag);
        assert_eq!(out.first(), jag.first());
        assert_eq!(out.last(), jag.last());
        assert_eq!(out[1], pos2(1.0, 2.0));
        assert_eq!(out.len(), jag.len());
    }

    #[test]
    fn an_eraser_takes_only_the_part_it_covers_and_leaves_two_strokes() {
        let line = [pos2(0.0, 0.0), pos2(10.0, 0.0)];
        let pieces = erased(&line, pos2(5.0, 0.0), 1.0).unwrap();
        assert_eq!(pieces.len(), 2);
        assert!(pieces[0].iter().all(|p| p.x < 4.0 + 1e-3));
        assert!(pieces[1].iter().all(|p| p.x > 6.0 - 1e-3));
        assert_eq!(pieces[0][0], pos2(0.0, 0.0));
        assert_eq!(*pieces[1].last().unwrap(), pos2(10.0, 0.0));
        assert!(erased(&line, pos2(5.0, 5.0), 1.0).is_none());
        // At an end, one piece is left; over the whole stroke, none.
        assert_eq!(erased(&line, pos2(0.0, 0.0), 1.0).unwrap().len(), 1);
        assert!(erased(&line, pos2(5.0, 0.0), 20.0).unwrap().is_empty());
    }

    #[test]
    fn a_highlighter_over_words_covers_the_range_it_touched_in_one_element() {
        let boxes = |key: &'static str, y: f32| {
            (0..5).map(move |i| {
                (
                    key,
                    Rect::from_min_size(pos2(i as f32 * 10.0, y), vec2(10.0, 8.0)),
                )
            })
        };
        let chars: Vec<(&str, Rect)> = boxes("title", 0.0).chain(boxes("body", 40.0)).collect();
        let stroke = [pos2(12.0, 3.0), pos2(31.0, 5.0)];
        let passed = passed_words(&stroke, chars.iter().map(|(k, r)| (*k, *r))).unwrap();
        assert_eq!(
            passed,
            Passed {
                key: "title".into(),
                from: 1,
                to: 4
            }
        );
        assert!(
            passed_words(
                &[pos2(0.0, 20.0), pos2(40.0, 20.0)],
                chars.iter().map(|(k, r)| (*k, *r))
            )
            .is_none()
        );
        let lines = line_strokes(&[Rect::from_min_max(pos2(10.0, 0.0), pos2(40.0, 8.0))]);
        assert_eq!(lines, vec![[pos2(10.0, 4.0), pos2(40.0, 4.0)]]);
    }
}
