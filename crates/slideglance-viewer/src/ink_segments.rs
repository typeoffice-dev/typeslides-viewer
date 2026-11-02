//! The segment eraser's geometry (viewer.md 「잉크 편집」 세그먼트 지우개, measured on PowerPoint
//! 16.114): the stretch of a stroke between the two places it crosses other strokes or ends that
//! holds the point nearest the eraser goes, what lies either side stays as strokes of their own.
//!
//! A [`Sheet`] holds the strokes of one slide with a grid over their segments, so one erase
//! looks at the segments near the eraser and, walking out from there along the stroke it takes,
//! at the segments near each stretch it passes until it meets a crossing on each side: the work
//! grows with the distance to the nearest crossings, not with the strokes' sizes multiplied.
//! Every comparison and grid cell visited is counted; past [`WORK_LIMIT`] the sheet stops
//! looking for crossings and an eraser takes the whole stroke it touches, as the plain stroke
//! eraser does, so one edit is bounded whatever the slide holds.

use std::collections::HashMap;

use egui::{Pos2, Rect, pos2};

/// The most work one sheet does for the erases of one edit: a segment compared with another, a
/// grid cell visited and a segment entered in the grid each count one.
pub(crate) const WORK_LIMIT: u64 = 4_000_000;

/// The most cells a segment is entered in; a longer one is kept in a list every look reads.
const MAX_CELLS_PER_SEGMENT: i64 = 16;

/// How many cells the strokes' widest extent is cut into at most.
const CELLS_PER_SIDE: f32 = 1024.0;

/// A segment of a line of the sheet: the line and the place of the segment along it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    line: usize,
    seg: usize,
}

#[derive(Debug)]
struct Line {
    /// The finite points of the line.
    points: Vec<Pos2>,
    /// The box the points lie in; empty for a line with no point.
    bounds: Rect,
    /// Half the widest part of the stroke's nib, added to the eraser's reach.
    extra: f32,
    live: bool,
}

impl Line {
    fn new(points: Vec<Pos2>, extra: f32) -> Line {
        let points: Vec<Pos2> = points
            .into_iter()
            .filter(|p| p.x.is_finite() && p.y.is_finite())
            .collect();
        let bounds = bounds_of(&points);
        Line {
            points,
            bounds,
            extra,
            live: true,
        }
    }

    /// How many segments the line has: a single point counts as one segment of no length.
    fn segments(&self) -> usize {
        match self.points.len() {
            0 => 0,
            1 => 1,
            n => n - 1,
        }
    }

    fn segment(&self, i: usize) -> (Pos2, Pos2) {
        match self.points.len() {
            1 => (self.points[0], self.points[0]),
            _ => (self.points[i], self.points[i + 1]),
        }
    }
}

/// The box `points` lie in; [`Rect::NOTHING`] for none.
pub(crate) fn bounds_of(points: &[Pos2]) -> Rect {
    points.iter().fold(Rect::NOTHING, |r, p| Rect {
        min: pos2(r.min.x.min(p.x), r.min.y.min(p.y)),
        max: pos2(r.max.x.max(p.x), r.max.y.max(p.y)),
    })
}

#[derive(Debug)]
struct Grid {
    origin: Pos2,
    cell: f32,
    cells: HashMap<(i64, i64), Vec<Entry>>,
    long: Vec<Entry>,
}

impl Grid {
    fn cell_of(&self, p: Pos2) -> (i64, i64) {
        (
            ((p.x - self.origin.x) / self.cell).floor() as i64,
            ((p.y - self.origin.y) / self.cell).floor() as i64,
        )
    }

    /// The cells a box spans, as the corner cells.
    fn span(&self, r: Rect) -> ((i64, i64), (i64, i64)) {
        (self.cell_of(r.min), self.cell_of(r.max))
    }
}

/// What taking a stroke's segment leaves: the runs either side of it.
struct Cut {
    before: Option<Vec<Pos2>>,
    after: Option<Vec<Pos2>>,
}

/// The work of one edit ran past [`WORK_LIMIT`].
struct OverLimit;

/// The strokes of one slide as lines, the segment eraser's place to work on.
#[derive(Debug)]
pub(crate) struct Sheet {
    lines: Vec<Line>,
    /// For each line the sheet was made with, the live lines that make it up now, in order.
    chains: Vec<Vec<usize>>,
    touched: Vec<bool>,
    grid: Option<Grid>,
    grid_refused: bool,
    work: u64,
    limit: u64,
}

impl Sheet {
    /// A sheet of `lines`, each its points and half the widest part of its nib, with at most
    /// `limit` work for what is erased from it.
    pub(crate) fn new(lines: Vec<(Vec<Pos2>, f32)>, limit: u64) -> Sheet {
        let count = lines.len();
        Sheet {
            lines: lines
                .into_iter()
                .map(|(points, extra)| Line::new(points, extra))
                .collect(),
            chains: (0..count).map(|i| vec![i]).collect(),
            touched: vec![false; count],
            grid: None,
            grid_refused: false,
            work: 0,
            limit,
        }
    }

    /// How much work the erases made so far took.
    #[cfg(test)]
    pub(crate) fn work(&self) -> u64 {
        self.work
    }

    /// What is left of the line `owner` the sheet was made with: `None` when no erase touched
    /// it, else the runs, in order, that make it up (none when all of it went).
    pub(crate) fn left(&self, owner: usize) -> Option<Vec<&[Pos2]>> {
        self.touched.get(owner).copied().unwrap_or(false).then(|| {
            self.chains[owner]
                .iter()
                .map(|&i| self.lines[i].points.as_slice())
                .collect()
        })
    }

    fn spend(&mut self, units: u64) -> Result<(), OverLimit> {
        self.work = self.work.saturating_add(units);
        match self.work > self.limit {
            true => Err(OverLimit),
            false => Ok(()),
        }
    }

    /// Takes from every line an eraser at `at` reaching `reach` (plus the line's nib) touches the
    /// segment it holds, and says whether any was touched. The crossings are those of the lines
    /// as they stood before this erase.
    pub(crate) fn erase(&mut self, at: Pos2, reach: f32) -> bool {
        if !(reach.is_finite() && reach > 0.0 && at.x.is_finite() && at.y.is_finite()) {
            return false;
        }
        let near: Vec<usize> = (0..self.lines.len())
            .filter(|&i| {
                let line = &self.lines[i];
                line.live && line.bounds.expand(reach + line.extra).contains(at)
            })
            .collect();
        if near.is_empty() {
            return false;
        }
        self.ensure_grid(reach);
        let hits = self.nearest(&near, at, reach);
        if hits.is_empty() {
            return false;
        }
        let mut cuts = Vec::with_capacity(hits.len());
        for (line, seg, t) in hits {
            let cut = match self.grid.is_some() {
                true => self.cut(line, seg, t).ok(),
                false => None,
            };
            cuts.push((line, cut));
        }
        for (line, cut) in cuts {
            self.replace(line, cut);
        }
        true
    }

    /// Builds the grid when there is none and it can be afforded.
    fn ensure_grid(&mut self, reach: f32) {
        if self.grid.is_some() || self.grid_refused {
            return;
        }
        let mut bounds = Rect::NOTHING;
        let mut widest = 0.0_f32;
        for line in self.lines.iter().filter(|l| l.live && !l.points.is_empty()) {
            bounds = bounds.union(line.bounds);
            widest = widest.max(line.extra);
        }
        let extent = bounds.width().max(bounds.height()).max(f32::EPSILON);
        let cell = (2.0 * (reach + widest))
            .max(extent / CELLS_PER_SIDE)
            .max(f32::EPSILON);
        let mut grid = Grid {
            origin: bounds.min,
            cell,
            cells: HashMap::new(),
            long: Vec::new(),
        };
        for line in 0..self.lines.len() {
            if self.lines[line].live && self.insert_line(&mut grid, line).is_err() {
                self.grid_refused = true;
                return;
            }
        }
        self.grid = Some(grid);
    }

    /// Enters the segments of the line `line` in `grid`.
    fn insert_line(&mut self, grid: &mut Grid, line: usize) -> Result<(), OverLimit> {
        let count = self.lines[line].segments();
        self.spend(count as u64)?;
        for seg in 0..count {
            let (a, b) = self.lines[line].segment(seg);
            let (lo, hi) = grid.span(bounds_of(&[a, b]));
            let cells = (hi.0 - lo.0 + 1).saturating_mul(hi.1 - lo.1 + 1);
            let entry = Entry { line, seg };
            if cells > MAX_CELLS_PER_SEGMENT {
                grid.long.push(entry);
                continue;
            }
            for x in lo.0..=hi.0 {
                for y in lo.1..=hi.1 {
                    grid.cells.entry((x, y)).or_default().push(entry);
                }
            }
        }
        Ok(())
    }

    /// The entries whose cells the box `r` spans, each once, at the cost of the cells read.
    fn entries_near(&mut self, r: Rect) -> Result<Vec<Entry>, OverLimit> {
        let Some(grid) = self.grid.take() else {
            return Ok(Vec::new());
        };
        let (lo, hi) = grid.span(r);
        let cells = (hi.0 - lo.0 + 1).saturating_mul(hi.1 - lo.1 + 1);
        let mut found: Vec<Entry> = grid.long.clone();
        let spent = if cells > 0 && (cells as u64) <= grid.cells.len() as u64 {
            for x in lo.0..=hi.0 {
                for y in lo.1..=hi.1 {
                    if let Some(entries) = grid.cells.get(&(x, y)) {
                        found.extend_from_slice(entries);
                    }
                }
            }
            cells as u64 + found.len() as u64
        } else {
            // A box spanning more cells than the grid holds reads every cell there is.
            for entries in grid.cells.values() {
                found.extend_from_slice(entries);
            }
            grid.cells.len() as u64 + found.len() as u64
        };
        self.grid = Some(grid);
        self.spend(spent)?;
        found.sort_unstable();
        found.dedup();
        Ok(found)
    }

    /// For each of the lines `near` the eraser touches, its nearest segment and the share along
    /// it, the line first.
    fn nearest(&mut self, near: &[usize], at: Pos2, reach: f32) -> Vec<(usize, usize, f32)> {
        let wanted: Vec<bool> = {
            let mut wanted = vec![false; self.lines.len()];
            for &i in near {
                wanted[i] = true;
            }
            wanted
        };
        let widest = near
            .iter()
            .map(|&i| self.lines[i].extra)
            .fold(0.0_f32, f32::max);
        let candidates: Vec<Entry> = match self.grid.is_some() {
            true => {
                let r = Rect::from_min_max(at, at).expand(reach + widest);
                match self.entries_near(r) {
                    Ok(found) => found,
                    Err(OverLimit) => self.every_segment(near),
                }
            }
            false => self.every_segment(near),
        };
        let mut best: HashMap<usize, (f32, usize, f32)> = HashMap::new();
        for entry in candidates.into_iter().filter(|e| wanted[e.line]) {
            let line = &self.lines[entry.line];
            let (a, b) = line.segment(entry.seg);
            let ab = b - a;
            let len = ab.length_sq();
            let t = if len > 0.0 {
                ((at - a).dot(ab) / len).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let d = at.distance(a + ab * t);
            if d > reach + line.extra {
                continue;
            }
            let better = best
                .get(&entry.line)
                .is_none_or(|&(bd, bs, _)| d < bd || (d == bd && entry.seg < bs));
            if better {
                best.insert(entry.line, (d, entry.seg, t));
            }
        }
        let mut hits: Vec<(usize, usize, f32)> = best
            .into_iter()
            .map(|(line, (_, seg, t))| (line, seg, t))
            .collect();
        hits.sort_by_key(|h| h.0);
        hits
    }

    /// Every segment of the lines `lines`, for when the grid cannot be read.
    fn every_segment(&self, lines: &[usize]) -> Vec<Entry> {
        lines
            .iter()
            .flat_map(|&line| (0..self.lines[line].segments()).map(move |seg| Entry { line, seg }))
            .collect()
    }

    /// The crossings of the segment `seg` of `line` with the other lines, as the share along
    /// the segment and the point.
    fn crossings(&mut self, line: usize, seg: usize) -> Result<Vec<(f32, Pos2)>, OverLimit> {
        let (a, b) = self.lines[line].segment(seg);
        let found = self.entries_near(bounds_of(&[a, b]))?;
        let mut crossings = Vec::new();
        let mut compared = 0;
        for entry in found {
            let other = &self.lines[entry.line];
            if entry.line == line || !other.live || other.points.len() < 2 {
                continue;
            }
            compared += 1;
            let (c, d) = other.segment(entry.seg);
            if let Some(hit) = crossing(a, b, c, d) {
                crossings.push(hit);
            }
        }
        self.spend(compared)?;
        Ok(crossings)
    }

    /// What is left of the line `line` once the segment around the place `t` along its segment
    /// `seg` goes.
    fn cut(&mut self, line: usize, seg: usize, t: f32) -> Result<Cut, OverLimit> {
        let count = self.lines[line].points.len();
        let mut before = None;
        let mut after = None;
        // A line no other line's box meets crosses none and need not be walked.
        let bounds = self.lines[line].bounds;
        let meets = self.lines.iter().enumerate().any(|(i, other)| {
            i != line && other.live && other.points.len() >= 2 && other.bounds.intersects(bounds)
        });
        if count >= 2 && meets {
            let last = count - 2;
            for i in (0..=seg.min(last)).rev() {
                let found = self
                    .crossings(line, i)?
                    .into_iter()
                    .filter(|(u, _)| i < seg || *u < t)
                    .max_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((u, p)) = found {
                    let upto = i + usize::from(u >= 1.0);
                    let points = &self.lines[line].points;
                    let mut run: Vec<Pos2> = points[..=upto.min(count - 1)].to_vec();
                    run.push(p);
                    before = Some(run);
                    break;
                }
            }
            for i in seg..=last {
                let found = self
                    .crossings(line, i)?
                    .into_iter()
                    .filter(|(u, _)| i > seg || *u > t)
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((u, p)) = found {
                    let from = i + 1 + usize::from(u >= 1.0);
                    let points = &self.lines[line].points;
                    let mut run = vec![p];
                    run.extend_from_slice(&points[from.min(count)..]);
                    after = Some(run);
                    break;
                }
            }
        }
        Ok(Cut { before, after })
    }

    /// Puts the runs of `cut` in the place of `line`; with none (the work ran out) the line goes
    /// whole.
    fn replace(&mut self, line: usize, cut: Option<Cut>) {
        let runs: Vec<Vec<Pos2>> = cut
            .map(|c| c.before.into_iter().chain(c.after).collect())
            .unwrap_or_default();
        let extra = self.lines[line].extra;
        self.lines[line].live = false;
        let mut made = Vec::with_capacity(runs.len());
        for run in runs {
            let id = self.lines.len();
            self.lines.push(Line::new(run, extra));
            made.push(id);
        }
        if let Some(mut grid) = self.grid.take() {
            let mut refused = false;
            for &id in &made {
                if self.insert_line(&mut grid, id).is_err() {
                    refused = true;
                    break;
                }
            }
            match refused {
                true => self.grid_refused = true,
                false => self.grid = Some(grid),
            }
        }
        for owner in 0..self.chains.len() {
            if let Some(place) = self.chains[owner].iter().position(|&l| l == line) {
                self.chains[owner].splice(place..=place, made.iter().copied());
                self.touched[owner] = true;
                break;
            }
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The segment eraser before the grid: every crossing of the stroke with every other line,
    /// compared one by one. The sheet must answer as this does.
    fn reference(
        points: &[Pos2],
        others: &[&[Pos2]],
        at: Pos2,
        reach: f32,
    ) -> Option<Vec<Vec<Pos2>>> {
        let first = *points.first()?;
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

    /// What one erase of the line `which` of `lines` leaves of it, through a sheet.
    fn through_sheet(
        lines: &[Vec<Pos2>],
        which: usize,
        at: Pos2,
        reach: f32,
    ) -> Option<Vec<Vec<Pos2>>> {
        let mut sheet = Sheet::new(lines.iter().map(|l| (l.clone(), 0.0)).collect(), WORK_LIMIT);
        sheet.erase(at, reach);
        sheet
            .left(which)
            .map(|runs| runs.into_iter().map(<[Pos2]>::to_vec).collect())
    }

    /// A deterministic sequence in 0..1.
    struct Noise(u64);

    impl Noise {
        fn next(&mut self) -> f32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((self.0 >> 40) as f32) / (1u64 << 24) as f32
        }
    }

    /// A stroke of `points` points walking about `from` in steps of at most `step`.
    fn wander(noise: &mut Noise, from: Pos2, points: usize, step: f32) -> Vec<Pos2> {
        let mut at = from;
        (0..points)
            .map(|_| {
                at += egui::vec2(noise.next() - 0.5, noise.next() - 0.5) * 2.0 * step;
                at
            })
            .collect()
    }

    /// A stroke along y = 0 from x = 0 to 20 crossed by a vertical one at x = 10 (the segment
    /// eraser's measured case: the arm touched goes, the other arm stays).
    #[test]
    fn a_segment_eraser_takes_the_stretch_between_crossings_and_leaves_the_rest() {
        let line = vec![
            pos2(0.0, 0.0),
            pos2(5.0, 0.0),
            pos2(10.0, 0.0),
            pos2(20.0, 0.0),
        ];
        let upright = vec![pos2(10.0, -5.0), pos2(10.0, 5.0)];
        let lines = [line, upright];
        let right = through_sheet(&lines, 0, pos2(15.0, 1.0), 2.0).unwrap();
        assert_eq!(right.len(), 1, "{right:?}");
        assert_eq!(right[0].first(), Some(&pos2(0.0, 0.0)));
        assert_eq!(right[0].last(), Some(&pos2(10.0, 0.0)));
        let left = through_sheet(&lines, 0, pos2(3.0, 0.0), 2.0).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].first(), Some(&pos2(10.0, 0.0)));
        assert_eq!(left[0].last(), Some(&pos2(20.0, 0.0)));
        // Crossed by nothing, the stroke goes whole; out of reach, nothing goes.
        assert_eq!(
            through_sheet(&lines[..1], 0, pos2(15.0, 0.0), 2.0),
            Some(Vec::new())
        );
        assert_eq!(through_sheet(&lines, 0, pos2(15.0, 9.0), 2.0), None);
    }

    /// With a crossing on each side only the middle stretch goes.
    #[test]
    fn a_segment_between_two_crossings_leaves_both_ends() {
        let lines = [
            vec![pos2(0.0, 0.0), pos2(30.0, 0.0)],
            vec![pos2(10.0, -5.0), pos2(10.0, 5.0)],
            vec![pos2(20.0, -5.0), pos2(20.0, 5.0)],
        ];
        let kept = through_sheet(&lines, 0, pos2(15.0, 0.0), 1.0).unwrap();
        assert_eq!(kept.len(), 2, "{kept:?}");
        assert_eq!(kept[0].last(), Some(&pos2(10.0, 0.0)));
        assert_eq!(kept[1].first(), Some(&pos2(20.0, 0.0)));
    }

    /// Random strokes, an eraser at random places: the sheet leaves each stroke what the
    /// comparison of every segment with every other leaves it.
    #[test]
    fn the_sheet_leaves_what_comparing_every_segment_leaves() {
        let mut noise = Noise(7);
        for round in 0..40 {
            let lines: Vec<Vec<Pos2>> = (0..12)
                .map(|_| {
                    let from = pos2(noise.next() * 100.0, noise.next() * 100.0);
                    let count = 3 + (noise.next() * 30.0) as usize;
                    wander(&mut noise, from, count, 12.0)
                })
                .collect();
            let at = pos2(noise.next() * 100.0, noise.next() * 100.0);
            let reach = 2.0 + noise.next() * 8.0;
            let mut sheet =
                Sheet::new(lines.iter().map(|l| (l.clone(), 0.0)).collect(), WORK_LIMIT);
            sheet.erase(at, reach);
            for (i, line) in lines.iter().enumerate() {
                let others: Vec<&[Pos2]> = lines
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, l)| l.as_slice())
                    .collect();
                let expected = reference(line, &others, at, reach);
                let got: Option<Vec<Vec<Pos2>>> = sheet
                    .left(i)
                    .map(|runs| runs.into_iter().map(<[Pos2]>::to_vec).collect());
                assert_eq!(got, expected, "round {round}, line {i}");
            }
        }
    }

    /// A page of 500 strokes of 2,000 points each: erasing where a stroke crosses others costs
    /// the segments near the eraser and near the stretch it takes, not every stroke's segments
    /// against every other's (which is 500 x 2,000 x 499 x 1,999 comparisons).
    #[test]
    fn one_erase_on_a_page_of_five_hundred_long_strokes_stays_within_the_work_limit() {
        let mut noise = Noise(11);
        let lines: Vec<(Vec<Pos2>, f32)> = (0..500)
            .map(|i| {
                let y = i as f32 * 4.0;
                let points = (0..2000)
                    .map(|k| pos2(k as f32 * 0.5, y + noise.next() * 6.0))
                    .collect();
                (points, 0.5)
            })
            .collect();
        let mut sheet = Sheet::new(lines, WORK_LIMIT);
        assert!(sheet.erase(pos2(500.0, 1000.0), 3.0));
        assert!(sheet.work() <= WORK_LIMIT, "{}", sheet.work());
        assert!(
            sheet.left(250).is_some() || sheet.left(249).is_some() || sheet.left(251).is_some()
        );
    }

    /// One stroke of 200,000 points with nothing to cross: the stroke goes whole at the cost of
    /// entering it in the grid and the cells the eraser reads.
    #[test]
    fn one_erase_of_a_stroke_of_two_hundred_thousand_points_is_bounded() {
        let height = |k: f32| libm::sinf(k * 0.003) * 50.0;
        let points: Vec<Pos2> = (0..200_000)
            .map(|k| pos2(k as f32 * 0.01, height(k as f32)))
            .collect();
        let mut sheet = Sheet::new(vec![(points, 0.5)], WORK_LIMIT);
        assert!(sheet.erase(pos2(1000.0, height(100_000.0)), 3.0));
        assert!(sheet.work() <= 400_000, "{}", sheet.work());
        assert_eq!(sheet.left(0), Some(Vec::new()));
    }

    /// The same stroke with another crossing it far from the eraser: walking out to that
    /// crossing may cost more than the limit allows, and then the stroke goes whole.
    #[test]
    fn a_stroke_of_two_hundred_thousand_points_crossed_far_away_still_costs_a_bounded_edit() {
        let height = |k: f32| libm::sinf(k * 0.003) * 50.0;
        let points: Vec<Pos2> = (0..200_000)
            .map(|k| pos2(k as f32 * 0.01, height(k as f32)))
            .collect();
        let far = vec![pos2(1900.0, -80.0), pos2(1900.0, 80.0)];
        let mut sheet = Sheet::new(vec![(points, 0.5), (far, 0.5)], WORK_LIMIT);
        assert!(sheet.erase(pos2(10.0, height(1000.0)), 3.0));
        assert!(sheet.work() < WORK_LIMIT + 100_000, "{}", sheet.work());
        assert!(sheet.left(0).is_some());
    }

    /// With the work limit spent a stroke the eraser touches goes whole, as the plain stroke
    /// eraser takes it, and the erase still answers.
    #[test]
    fn past_the_work_limit_the_stroke_under_the_eraser_goes_whole() {
        let lines = vec![
            (vec![pos2(0.0, 0.0), pos2(30.0, 0.0)], 0.0),
            (vec![pos2(10.0, -5.0), pos2(10.0, 5.0)], 0.0),
            (vec![pos2(20.0, -5.0), pos2(20.0, 5.0)], 0.0),
        ];
        let mut sheet = Sheet::new(lines.clone(), 4);
        assert!(sheet.erase(pos2(15.0, 0.0), 1.0));
        assert_eq!(sheet.left(0), Some(Vec::new()), "the whole stroke went");
        let mut sheet = Sheet::new(lines, WORK_LIMIT);
        assert!(sheet.erase(pos2(15.0, 0.0), 1.0));
        assert_eq!(sheet.left(0).map(|r| r.len()), Some(2));
    }

    /// An erase that walks along a stroke cuts one stretch after another.
    #[test]
    fn erasing_again_cuts_the_runs_that_were_left() {
        let lines = vec![
            (vec![pos2(0.0, 0.0), pos2(40.0, 0.0)], 0.0),
            (vec![pos2(10.0, -5.0), pos2(10.0, 5.0)], 0.0),
            (vec![pos2(20.0, -5.0), pos2(20.0, 5.0)], 0.0),
            (vec![pos2(30.0, -5.0), pos2(30.0, 5.0)], 0.0),
        ];
        let mut sheet = Sheet::new(lines, WORK_LIMIT);
        assert!(sheet.erase(pos2(15.0, 0.0), 1.0));
        assert!(sheet.erase(pos2(25.0, 0.0), 1.0));
        let runs = sheet.left(0).unwrap();
        assert_eq!(runs.first().and_then(|r| r.last()), Some(&pos2(10.0, 0.0)));
        assert_eq!(runs.last().and_then(|r| r.first()), Some(&pos2(30.0, 0.0)));
        assert_eq!(runs.last().and_then(|r| r.last()), Some(&pos2(40.0, 0.0)));
    }
}
