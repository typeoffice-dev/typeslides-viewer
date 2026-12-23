//! What an edit of a presentation's saved ink does to the strokes of one slide (viewer.md 「잉크
//! 편집」): the erasers' cuts, the picked strokes deleted, recoloured, given another width or
//! moved, and the strokes a paste adds. Each works on the slide's parts as the app holds them
//! (each part's file and its traces, placed in EMU) and changes nothing else, so the app that
//! asks for the edit (the viewer's ink history, the editor's command table) writes what it
//! answers as one edit of that slide.
//!
//! Live editing: an edit reads and changes the traces of the one slide it is on; the app writes
//! the parts it changed as one source patch and builds that slide alone.

use egui::{Pos2, Rect};
use typecore_model::ink::{InkBrush, InkPoint, InkRasterOp, InkTrace};

use super::aids::erased;
use super::geometry::{EMU_PER_PX, px_points};
use super::kept::{HIGHLIGHTER_EMU, PEN_EMU, rgb_of};
use super::segments::{Sheet, WORK_LIMIT, bounds_of};
use crate::show::strokes::{InkColor, Width};

/// How far strokes pasted onto the slide they were copied from move down and right: half a
/// centimetre, in EMU.
pub const PASTE_OFFSET_EMU: f64 = 180_000.0;

/// A trace the part eraser works on: the trace, its points in slide pixels once an eraser came
/// near, and the box they lie in.
struct Worked {
    trace: InkTrace,
    px: Option<Vec<Pos2>>,
    bounds: Rect,
    half: f32,
}

impl Worked {
    fn new(trace: InkTrace, bounds: Rect) -> Worked {
        let half = (trace.brush.width.max(trace.brush.height) / EMU_PER_PX / 2.0) as f32;
        Worked {
            trace,
            px: None,
            bounds,
            half,
        }
    }
}

/// The trace through `points` (slide pixels) with the brush and time of `trace`.
fn trace_along(trace: &InkTrace, points: &[Pos2]) -> InkTrace {
    InkTrace {
        brush: trace.brush.clone(),
        at: trace.at,
        points: points
            .iter()
            .map(|p| InkPoint {
                x: f64::from(p.x) * EMU_PER_PX,
                y: f64::from(p.y) * EMU_PER_PX,
                pressure: None,
            })
            .collect(),
    }
}

/// `traces` with the part of each that an eraser passing the places `path` (slide pixels)
/// reaching `reach` takes, what is left of each a trace of its own; `None` when it touches none.
/// A trace is read only for the places its box lies within reach of, and the box is worked out
/// once, so a long path over many long strokes costs what the strokes near the path hold.
#[must_use]
pub fn erase_traces(traces: &[InkTrace], path: &[Pos2], reach: f32) -> Option<Vec<InkTrace>> {
    let mut items: Vec<Worked> = traces
        .iter()
        .map(|t| Worked::new(t.clone(), bounds_of(&px_points(t))))
        .collect();
    let mut touched = false;
    for at in path {
        let mut next: Vec<Worked> = Vec::with_capacity(items.len());
        for mut item in items {
            if !item.bounds.expand(reach + item.half).contains(*at) {
                next.push(item);
                continue;
            }
            let px = item.px.take().unwrap_or_else(|| px_points(&item.trace));
            match erased(&px, *at, reach + item.half) {
                Some(pieces) => {
                    touched = true;
                    next.extend(pieces.into_iter().map(|piece| {
                        let bounds = bounds_of(&piece);
                        Worked::new(trace_along(&item.trace, &piece), bounds)
                    }));
                }
                None => {
                    item.px = Some(px);
                    next.push(item);
                }
            }
        }
        items = next;
    }
    touched.then(|| items.into_iter().map(|i| i.trace).collect())
}

/// Takes from every trace of `parts` the part an eraser passing the places `path` (slide
/// pixels) reaching `reach` covers ([`erase_traces`]), part by part.
pub fn erase_part(parts: &mut [(String, Vec<InkTrace>)], path: &[Pos2], reach: f32) {
    for (_, traces) in parts.iter_mut() {
        if let Some(left) = erase_traces(traces, path, reach) {
            *traces = left;
        }
    }
}

/// Takes from every trace of `parts` the segment an eraser passing the places `path` (slide
/// pixels) reaching `reach` touches: the stretch between the places the trace crosses the other
/// traces of every part. The trace is replaced by what lies either side, each a trace of its own
/// with the trace's brush. Says whether any went.
pub fn erase_segments(parts: &mut [(String, Vec<InkTrace>)], path: &[Pos2], reach: f32) -> bool {
    let traces: Vec<&InkTrace> = parts.iter().flat_map(|(_, t)| t.iter()).collect();
    let mut sheet = Sheet::new(
        traces
            .iter()
            .map(|t| {
                let half = (t.brush.width.max(t.brush.height) / EMU_PER_PX / 2.0) as f32;
                (px_points(t), half)
            })
            .collect(),
        WORK_LIMIT,
    );
    let mut touched = false;
    for at in path {
        touched |= sheet.erase(*at, reach);
    }
    if !touched {
        return false;
    }
    let mut index = 0;
    for (_, traces) in parts.iter_mut() {
        let mut out = Vec::with_capacity(traces.len());
        for trace in traces.iter() {
            match sheet.left(index) {
                Some(runs) => out.extend(runs.into_iter().map(|run| trace_along(trace, run))),
                None => out.push(trace.clone()),
            }
            index += 1;
        }
        *traces = out;
    }
    true
}

/// Takes the strokes `picks` (each a part's file and the stroke's place in it) out of `parts`
/// whole, a part's in place order from its last.
pub fn erase_strokes(parts: &mut [(String, Vec<InkTrace>)], picks: &[(String, usize)]) {
    change_picked(parts, picks, delete);
}

/// Takes the traces at `places` (in order) out of `traces`.
pub fn delete(traces: &mut Vec<InkTrace>, places: &[usize]) {
    for &place in places.iter().rev() {
        if place < traces.len() {
            traces.remove(place);
        }
    }
}

/// Hands `change` the traces of each part of `parts` that `picks` (each a part's file and the
/// stroke's place in it) names a stroke of, with the places picked in it, in order.
pub fn change_picked(
    parts: &mut [(String, Vec<InkTrace>)],
    picks: &[(String, usize)],
    change: impl Fn(&mut Vec<InkTrace>, &[usize]),
) {
    for (asset, traces) in parts.iter_mut() {
        let mut places: Vec<usize> = picks
            .iter()
            .filter(|(a, _)| a == asset)
            .map(|(_, place)| *place)
            .collect();
        if places.is_empty() {
            continue;
        }
        places.sort_unstable();
        places.dedup();
        change(traces, &places);
    }
}

/// Gives the traces at `places` of `traces` the colour at `index` of the pen's colours, a
/// highlighter's too.
pub fn recolour(traces: &mut [InkTrace], places: &[usize], index: usize) {
    let rgb = rgb_of(InkColor::Menu(index));
    for &place in places {
        if let Some(t) = traces.get_mut(place) {
            t.brush = recoloured(&t.brush, rgb);
        }
    }
}

/// Gives the traces at `places` of `traces` the width `width`.
pub fn rewidth(traces: &mut [InkTrace], places: &[usize], width: Width) {
    for &place in places {
        if let Some(t) = traces.get_mut(place) {
            t.brush = rewidthed(&t.brush, width);
        }
    }
}

/// Moves and scales the traces at `places` of `traces` by `map`, a map of slide pixels; the
/// pen's width stays.
pub fn transform(traces: &mut [InkTrace], places: &[usize], map: impl Fn(Pos2) -> Pos2) {
    for &place in places {
        if let Some(t) = traces.get_mut(place) {
            for p in &mut t.points {
                let at = map(Pos2::new(
                    (p.x / EMU_PER_PX) as f32,
                    (p.y / EMU_PER_PX) as f32,
                ));
                p.x = f64::from(at.x) * EMU_PER_PX;
                p.y = f64::from(at.y) * EMU_PER_PX;
            }
        }
    }
}

/// A brush with the colour `rgb`, the pen's and the highlighter's alike.
#[must_use]
pub fn recoloured(brush: &InkBrush, rgb: [u8; 3]) -> InkBrush {
    InkBrush {
        color: rgb,
        ..brush.clone()
    }
}

/// A brush of the width `width`: the pen or the highlighter PowerPoint keeps, scaled.
#[must_use]
pub fn rewidthed(brush: &InkBrush, width: Width) -> InkBrush {
    let factor = f64::from(width.factor());
    match brush.raster_op {
        InkRasterOp::CopyPen => InkBrush {
            width: PEN_EMU * factor,
            height: PEN_EMU * factor,
            ..brush.clone()
        },
        InkRasterOp::MaskPen => InkBrush {
            width: HIGHLIGHTER_EMU.0 * factor,
            height: HIGHLIGHTER_EMU.1 * factor,
            ..brush.clone()
        },
    }
}

/// The parts a paste of `copied` adds at the time `now` (milliseconds): the highlighter's
/// strokes in one and the pen's in the other, each drawn now one after another as they were
/// before, moved [`PASTE_OFFSET_EMU`] down and right when `same_slide` (pasted onto the slide
/// they were copied from).
#[must_use]
pub fn pasted(copied: &[InkTrace], same_slide: bool, now: f64) -> [Vec<InkTrace>; 2] {
    let offset = if same_slide { PASTE_OFFSET_EMU } else { 0.0 };
    let first = copied.iter().filter_map(|t| t.at).min_by(f64::total_cmp);
    let moved = |t: &InkTrace| InkTrace {
        brush: t.brush.clone(),
        at: Some(now + t.at.zip(first).map_or(0.0, |(at, first)| at - first)),
        points: t
            .points
            .iter()
            .map(|p| InkPoint {
                x: p.x + offset,
                y: p.y + offset,
                pressure: p.pressure,
            })
            .collect(),
    };
    let (marks, pens): (Vec<InkTrace>, Vec<InkTrace>) = copied
        .iter()
        .map(moved)
        .partition(|t| t.brush.raster_op == InkRasterOp::MaskPen);
    [marks, pens]
}

#[cfg(test)]
mod tests {
    use egui::pos2;
    use typecore_model::ink::InkTip;

    use super::*;
    use crate::show::ink::kept::{MOUSE_PRESSURE, brush_of, kept_parts};
    use crate::show::strokes::{HIGHLIGHTER_YELLOW, Nib, Stroke};

    fn trace(y: f64) -> InkTrace {
        InkTrace {
            brush: InkBrush::default(),
            points: vec![
                InkPoint {
                    x: 0.0,
                    y,
                    pressure: None,
                },
                InkPoint {
                    x: 952_500.0,
                    y,
                    pressure: None,
                },
            ],
            at: None,
        }
    }

    #[test]
    fn a_trace_from_a_crafted_file_erases_in_bounded_work() {
        // Points a hostile file may place: past f32's range once in pixels, and a reach far
        // smaller than the stroke.
        let mut far = trace(0.0);
        far.points[1].x = 1.0e300;
        far.points.push(InkPoint {
            x: -1.0e300,
            y: 1.0e300,
            pressure: None,
        });
        let out = erase_traces(&[far], &[pos2(0.0, 0.0)], 1.0e-9);
        let points: usize = out.iter().flatten().map(|t| t.points.len()).sum();
        assert!(points <= 8, "{points}");
        assert!(
            out.iter()
                .flatten()
                .flat_map(|t| &t.points)
                .all(|p| p.x.is_finite() && p.y.is_finite())
        );
    }

    #[test]
    fn an_eraser_leaves_what_it_does_not_cover_as_traces_of_their_own() {
        let traces = vec![trace(0.0)];
        let out = erase_traces(&traces, &[pos2(50.0, 0.0)], 2.0).unwrap();
        assert_eq!(out.len(), 2);
        assert!(erase_traces(&traces, &[pos2(50.0, 40.0)], 2.0).is_none());
    }

    #[test]
    fn the_strokes_picked_go_whole_and_the_others_stay() {
        let mut parts = vec![
            (
                "ink1.xml".to_string(),
                vec![trace(0.0), trace(10.0), trace(20.0)],
            ),
            ("ink2.xml".to_string(), vec![trace(30.0)]),
        ];
        let picks = [
            ("ink1.xml".to_string(), 2),
            ("ink1.xml".to_string(), 0),
            ("ink1.xml".to_string(), 2),
        ];
        erase_strokes(&mut parts, &picks);
        assert_eq!(parts[0].1, vec![trace(10.0)]);
        assert_eq!(parts[1].1, vec![trace(30.0)]);
    }

    #[test]
    fn a_picked_stroke_moves_by_the_map_and_keeps_its_brush() {
        let mut traces = vec![trace(0.0), trace(95_250.0)];
        transform(&mut traces, &[1], |p| p + egui::vec2(10.0, 0.0));
        assert_eq!(traces[0], trace(0.0));
        assert_eq!(traces[1].points[0].x, 95_250.0);
        assert_eq!(traces[1].points[0].y, 95_250.0);
        assert_eq!(traces[1].brush, InkBrush::default());
    }

    #[test]
    fn a_paste_on_its_own_slide_moves_half_a_centimetre_and_keeps_its_rhythm() {
        let mut pen = trace(0.0);
        pen.at = Some(1_000.0);
        let mut mark = trace(0.0);
        mark.brush.raster_op = InkRasterOp::MaskPen;
        mark.at = Some(1_500.0);
        let [marks, pens] = pasted(&[pen.clone(), mark], true, 9_000.0);
        assert_eq!(marks.len(), 1);
        assert_eq!(pens.len(), 1);
        assert_eq!(pens[0].at, Some(9_000.0));
        assert_eq!(marks[0].at, Some(9_500.0));
        assert_eq!(pens[0].points[0].x, PASTE_OFFSET_EMU);
        let [_, elsewhere] = pasted(&[pen], false, 9_000.0);
        assert_eq!(elsewhere[0].points[0].x, 0.0);
    }

    #[test]
    fn a_show_s_strokes_are_kept_as_powerpoint_keeps_them() {
        let pen = Stroke {
            nib: Nib::Pen,
            color: InkColor::Menu(0),
            width: Width::Thick,
            points: vec![pos2(0.5, 0.25)],
            force: Vec::new(),
            at: Some(1_793_409_431_413.0),
            times: Vec::new(),
        };
        let highlighter = Stroke {
            nib: Nib::Highlighter,
            color: HIGHLIGHTER_YELLOW,
            width: Width::Medium,
            points: vec![pos2(0.1, 0.1), pos2(0.4, 0.1)],
            at: Some(1_793_409_433_247.0),
            ..pen.clone()
        };
        let rgb = |c: InkColor| match c {
            InkColor::Rgb(r, g, b) => [r, g, b],
            InkColor::Menu(_) => [1, 2, 3],
        };
        let parts = kept_parts(&[pen, highlighter], 6_858_000.0, rgb);
        // The highlighter's part first, then the pen's.
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0][0].brush.raster_op, InkRasterOp::MaskPen);
        assert_eq!(parts[0][0].brush.color, [0xFF, 0xFF, 0x00]);
        assert_eq!(parts[0][0].points[0].pressure, None);
        // Each stroke is kept with the time it was started at.
        assert_eq!(parts[0][0].at, Some(1_793_409_433_247.0));
        let pen = &parts[1][0];
        assert_eq!(pen.at, Some(1_793_409_431_413.0));
        assert_eq!(pen.points[0].x, 3_429_000.0);
        assert_eq!(pen.points[0].y, 1_714_500.0);
        assert_eq!(pen.points[0].pressure, Some(MOUSE_PRESSURE));
        assert_eq!(pen.brush.color, [1, 2, 3]);
        assert!((pen.brush.width - 2.0 * PEN_EMU).abs() < 1e-6);
    }

    /// The highlighter is kept as PowerPoint keeps it: a rectangle tip of 0.08819 by 0.35278 cm
    /// in `#FFFF00` that masks what is under it, fitted to no curve, and the thin and thick
    /// widths are half and twice that size.
    #[test]
    fn the_highlighter_is_kept_at_its_measured_size_and_thin_and_thick_scale_it() {
        let stroke = |width: Width| Stroke {
            nib: Nib::Highlighter,
            color: HIGHLIGHTER_YELLOW,
            width,
            points: vec![pos2(0.1, 0.1), pos2(0.4, 0.1)],
            force: Vec::new(),
            at: None,
            times: Vec::new(),
        };
        let rgb = [0xFF, 0xFF, 0x00];
        let medium = brush_of(&stroke(Width::Medium), rgb);
        assert!((medium.width - 0.08819 * 360_000.0).abs() < 1e-6);
        assert!((medium.height - 0.35278 * 360_000.0).abs() < 1e-6);
        assert_eq!(medium.color, rgb);
        assert_eq!(medium.tip, InkTip::Rectangle);
        assert_eq!(medium.raster_op, InkRasterOp::MaskPen);
        assert!(!medium.fit_to_curve && !medium.ignore_pressure);
        let thin = brush_of(&stroke(Width::Thin), rgb);
        let thick = brush_of(&stroke(Width::Thick), rgb);
        assert!((thin.width - 0.5 * medium.width).abs() < 1e-6);
        assert!((thin.height - 0.5 * medium.height).abs() < 1e-6);
        assert!((thick.width - 2.0 * medium.width).abs() < 1e-6);
        assert!((thick.height - 2.0 * medium.height).abs() < 1e-6);
        // A kept stroke given another width is scaled the same way.
        assert_eq!(rewidthed(&medium, Width::Thin).width, thin.width);
        assert_eq!(rewidthed(&medium, Width::Thick).height, thick.height);
    }
}
