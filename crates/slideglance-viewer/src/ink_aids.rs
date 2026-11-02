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
/// part it covers: the runs of the stroke outside its reach, each a stroke of its own. Each
/// segment is cut where it enters and leaves the eraser's circle, so the work and the points
/// added are two per segment at most whatever the stroke's size: a stroke read from a file with
/// far-flung points costs no more than any other. Points that are not finite are left out.
/// `None` when the eraser touches nothing, or its reach is not a positive finite length.
pub(crate) fn erased(points: &[Pos2], at: Pos2, reach: f32) -> Option<Vec<Vec<Pos2>>> {
    if !(reach.is_finite() && reach > 0.0 && at.x.is_finite() && at.y.is_finite()) {
        return None;
    }
    let points: Vec<Pos2> = points
        .iter()
        .copied()
        .filter(|p| p.x.is_finite() && p.y.is_finite())
        .collect();
    let first = *points.first()?;
    let inside = |p: Pos2| p.distance(at) <= reach;
    let cuts: Vec<Option<(f32, f32)>> = points
        .windows(2)
        .map(|w| circle_span(w[0], w[1], at, reach))
        .collect();
    if !inside(first) && cuts.iter().all(Option::is_none) {
        return None;
    }
    let mut pieces: Vec<Vec<Pos2>> = Vec::new();
    let mut run: Vec<Pos2> = Vec::new();
    if !inside(first) {
        run.push(first);
    }
    for (w, cut) in points.windows(2).zip(cuts) {
        let (a, b) = (w[0], w[1]);
        match cut {
            None => run.push(b),
            Some((t0, t1)) => {
                if t0 > 0.0 {
                    run.push(a + (b - a) * t0);
                }
                if !run.is_empty() {
                    pieces.push(std::mem::take(&mut run));
                }
                if t1 < 1.0 {
                    run.push(a + (b - a) * t1);
                    run.push(b);
                }
            }
        }
    }
    if !run.is_empty() {
        pieces.push(run);
    }
    Some(pieces)
}

/// What is left of a stroke along `points` when a segment eraser at `at` reaching `reach` takes
/// the segment it touches (viewer.md 「잉크 편집」 세그먼트 지우개, measured on PowerPoint 16.114):
/// the stretch of the stroke between the two places it crosses other strokes (`others`) or
/// ends that holds the point nearest the eraser. What lies on either side stays, each a stroke
/// of its own. A stroke crossed by none goes whole. `None` when the eraser touches nothing or
/// its reach is not a positive finite length; points that are not finite are left out.
pub(crate) fn segment_erased(
    points: &[Pos2],
    others: &[&[Pos2]],
    at: Pos2,
    reach: f32,
) -> Option<Vec<Vec<Pos2>>> {
    if !(reach.is_finite() && reach > 0.0 && at.x.is_finite() && at.y.is_finite()) {
        return None;
    }
    let points: Vec<Pos2> = points
        .iter()
        .copied()
        .filter(|p| p.x.is_finite() && p.y.is_finite())
        .collect();
    let first = *points.first()?;
    // The stroke's place nearest the eraser, as its segment and the share along it.
    let mut nearest: Option<(f32, usize, f32)> = None;
    if points.len() == 1 {
        let d = first.distance(at);
        if d <= reach {
            nearest = Some((d, 0, 0.0));
        }
    }
    for (i, w) in points.windows(2).enumerate() {
        let ab = w[1] - w[0];
        let len = ab.length_sq();
        let t = if len > 0.0 {
            ((at - w[0]).dot(ab) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let d = at.distance(w[0] + ab * t);
        if d <= reach && nearest.is_none_or(|(best, ..)| d < best) {
            nearest = Some((d, i, t));
        }
    }
    let (_, seg, t) = nearest?;
    let here = seg as f32 + t;
    // Where the stroke crosses the others, as its places along it, in order.
    let mut crossings: Vec<(f32, Pos2)> = Vec::new();
    for (i, w) in points.windows(2).enumerate() {
        for other in others {
            for o in other.windows(2) {
                if let Some((u, p)) = crossing(w[0], w[1], o[0], o[1]) {
                    crossings.push((i as f32 + u, p));
                }
            }
        }
    }
    crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
    let before = crossings.iter().rev().find(|(s, _)| *s < here);
    let after = crossings.iter().find(|(s, _)| *s > here);
    let mut pieces = Vec::new();
    if let Some((s, p)) = before {
        let upto = s.floor() as usize;
        let mut run: Vec<Pos2> = points[..=upto.min(points.len() - 1)].to_vec();
        run.push(*p);
        pieces.push(run);
    }
    if let Some((s, p)) = after {
        let from = s.floor() as usize + 1;
        let mut run = vec![*p];
        run.extend_from_slice(&points[from.min(points.len())..]);
        pieces.push(run);
    }
    Some(pieces)
}

/// Where the segment `a` to `b` crosses the segment `c` to `d`: the share along `a` to `b` and
/// the point; `None` when they are parallel or do not meet.
fn crossing(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> Option<(f32, Pos2)> {
    let (r, s) = (b - a, d - c);
    let denom = r.x * s.y - r.y * s.x;
    if !denom.is_finite() || denom.abs() <= f32::EPSILON {
        return None;
    }
    let ca = c - a;
    let u = (ca.x * s.y - ca.y * s.x) / denom;
    let v = (ca.x * r.y - ca.y * r.x) / denom;
    ((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)).then(|| (u, a + r * u))
}

/// The points an eraser passes between `from` and `to`, `to` last: the line is cut into steps
/// of at most `step` so a quick move leaves no gap an eraser's circle could slip through. At
/// most [`SWEEP_LIMIT`] points come back; a longer line is cut into that many equal steps.
pub(crate) fn swept(from: Pos2, to: Pos2, step: f32) -> Vec<Pos2> {
    let length = (to - from).length();
    if !(length.is_finite() && step.is_finite() && step > 0.0) || length <= step {
        return vec![to];
    }
    let count = ((length / step).ceil() as usize).clamp(1, SWEEP_LIMIT);
    (1..=count)
        .map(|i| from + (to - from) * (i as f32 / count as f32))
        .collect()
}

/// The most points [`swept`] gives for one move.
pub(crate) const SWEEP_LIMIT: usize = 256;

/// The part of the segment `a` to `b` within `reach` of `at`, as the segment's parameters where
/// it enters and leaves that circle, clipped to the segment; `None` when it stays outside.
fn circle_span(a: Pos2, b: Pos2, at: Pos2, reach: f32) -> Option<(f32, f32)> {
    let (d, f) = (b - a, a - at);
    let (qa, qb, qc) = (d.dot(d), 2.0 * f.dot(d), f.dot(f) - reach * reach);
    if !(qa.is_finite() && qb.is_finite() && qc.is_finite()) {
        return None;
    }
    if qa <= f32::EPSILON {
        return (qc <= 0.0).then_some((0.0, 1.0));
    }
    let disc = qb * qb - 4.0 * qa * qc;
    if disc.is_nan() || disc < 0.0 {
        return None;
    }
    let root = disc.sqrt();
    let (t0, t1) = ((-qb - root) / (2.0 * qa), (-qb + root) / (2.0 * qa));
    if t1 < 0.0 || t0 > 1.0 {
        return None;
    }
    Some((t0.max(0.0), t1.min(1.0)))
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

    /// A stroke along y = 0 from x = 0 to 20 crossed by a vertical one at x = 10 (the segment
    /// eraser's measured case: the arm touched goes, the other arm stays).
    #[test]
    fn a_segment_eraser_takes_the_stretch_between_crossings_and_leaves_the_rest() {
        let line = [
            pos2(0.0, 0.0),
            pos2(5.0, 0.0),
            pos2(10.0, 0.0),
            pos2(20.0, 0.0),
        ];
        let upright = [pos2(10.0, -5.0), pos2(10.0, 5.0)];
        let others: [&[Pos2]; 1] = [&upright];
        let right = segment_erased(&line, &others, pos2(15.0, 1.0), 2.0).unwrap();
        assert_eq!(right.len(), 1, "{right:?}");
        assert_eq!(right[0].first(), Some(&pos2(0.0, 0.0)));
        assert_eq!(right[0].last(), Some(&pos2(10.0, 0.0)));
        let left = segment_erased(&line, &others, pos2(3.0, 0.0), 2.0).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].first(), Some(&pos2(10.0, 0.0)));
        assert_eq!(left[0].last(), Some(&pos2(20.0, 0.0)));
        // Crossed by nothing, the stroke goes whole; out of reach, nothing goes.
        assert_eq!(
            segment_erased(&line, &[], pos2(15.0, 0.0), 2.0),
            Some(Vec::new())
        );
        assert_eq!(segment_erased(&line, &others, pos2(15.0, 9.0), 2.0), None);
    }

    /// With a crossing on each side only the middle stretch goes.
    #[test]
    fn a_segment_between_two_crossings_leaves_both_ends() {
        let line = [pos2(0.0, 0.0), pos2(30.0, 0.0)];
        let (a, b) = (
            [pos2(10.0, -5.0), pos2(10.0, 5.0)],
            [pos2(20.0, -5.0), pos2(20.0, 5.0)],
        );
        let others: [&[Pos2]; 2] = [&a, &b];
        let kept = segment_erased(&line, &others, pos2(15.0, 0.0), 1.0).unwrap();
        assert_eq!(kept.len(), 2, "{kept:?}");
        assert_eq!(kept[0].last(), Some(&pos2(10.0, 0.0)));
        assert_eq!(kept[1].first(), Some(&pos2(20.0, 0.0)));
    }

    #[test]
    fn a_swept_move_leaves_no_step_longer_than_the_step_and_is_bounded() {
        let points = swept(pos2(0.0, 0.0), pos2(100.0, 0.0), 3.0);
        assert_eq!(points.last(), Some(&pos2(100.0, 0.0)));
        let mut last = pos2(0.0, 0.0);
        for p in &points {
            assert!((*p - last).length() <= 3.0 + 1e-3, "{last:?} {p:?}");
            last = *p;
        }
        assert_eq!(
            swept(pos2(0.0, 0.0), pos2(2.0, 0.0), 3.0),
            vec![pos2(2.0, 0.0)]
        );
        // A crafted move across a huge distance gives a bounded number of points.
        assert_eq!(
            swept(pos2(0.0, 0.0), pos2(1e9, 0.0), 3.0).len(),
            SWEEP_LIMIT
        );
        assert_eq!(
            swept(pos2(0.0, 0.0), pos2(f32::INFINITY, 0.0), 3.0).len(),
            1
        );
        assert_eq!(swept(pos2(0.0, 0.0), pos2(9.0, 0.0), f32::NAN).len(), 1);
    }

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
    fn far_flung_and_unfinite_points_cost_two_cuts_a_segment() {
        // A stroke read from a file: one point far off, one not finite, a reach far smaller
        // than the stroke. The eraser still answers at once with bounded points.
        let points = [
            pos2(0.0, 0.0),
            pos2(1.0e15, 0.0),
            pos2(f32::NAN, 1.0),
            pos2(f32::INFINITY, 5.0),
            pos2(1.0e15, 10.0),
        ];
        // Cut at a vertex the eraser stands on; f32 cannot place a cut finer than that here.
        let pieces = erased(&points, pos2(1.0e15, 0.0), 1.0e-6).unwrap();
        assert!(
            pieces.iter().map(Vec::len).sum::<usize>() <= 6,
            "{pieces:?}"
        );
        assert!(
            pieces
                .iter()
                .flatten()
                .all(|p| p.x.is_finite() && p.y.is_finite())
        );
        // Past where a square stays finite, a segment is not cut at all rather than cut forever.
        let beyond = [pos2(0.0, 0.0), pos2(1.0e30, 0.0)];
        assert!(erased(&beyond, pos2(5.0e29, 0.0), 1.0e-6).is_none_or(|p| p.len() <= 2));
        assert_eq!(erased(&points, pos2(0.0, 0.0), f32::NAN), None);
        assert_eq!(erased(&points, pos2(0.0, 0.0), 0.0), None);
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
