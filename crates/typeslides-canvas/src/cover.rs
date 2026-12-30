//! The triangles the screen draws a kept picture in ([`Cover`]), for the changes between slides
//! that show a slide through a shape or laid on planes: a frame of them costs its triangles and no
//! raster of the slide.
//!
//! A mask ([`Cover::of_mask`]) gives each corner the alpha it has there: the slide that comes is
//! seen through a shape that moves every frame (a dissolve's cells, a circle, a diamond, a plus, a
//! wedge, a wheel, strips). A warp ([`Cover::of_warp`]) gives each corner the point of the slide
//! that lies there and its light: blinds, a checkerboard's cards, a comb's bands, doors. The
//! backend gives a pixel to the triangle of a warp its middle lies in, as a screen does, so both
//! draw the same edges.
//!
//! Triangles drawn one after another give an opaque picture the alpha the mask's own items, drawn
//! over one another, add up to: seen through `a` and then through `b` it covers `a + b - ab`. So
//! items may lie over one another, as a wheel's nested sectors do; the parts of one item may not
//! ([`apart`]), and neither may parts added to one another (the eighths of a plus), which then show
//! what they do drawn one after another.

use typecore_draw::{
    Affine, Compose, EdgeMode, GradientStop, Group, Item, LinearGradient, Mask, MaskKind, Opacity,
    Paint, Path, PathEl, Point, RadialGradient, Rect as PageRect, Spread, Warp,
};

/// The straight pieces a circle of a radial gradient is drawn in: at 2,000 pixels across the
/// chord stays within a third of a pixel of the circle.
const CIRCLE_PIECES: u32 = 128;

/// The most triangles a mask is drawn in; one that takes more is drawn into the picture.
const MOST_TRIANGLES: usize = 1 << 16;

/// How far two edges of one place may differ in the mask's own space, by rounding.
const NEAR: f64 = 1e-6;

/// A corner of a triangle: where it stands, the point of the picture there and how that is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Corner {
    pub to: Point,
    pub from: Point,
    pub alpha: f32,
    /// The light the picture keeps, 0 for black.
    pub light: f32,
}

impl Corner {
    /// The corner of a mask at `at`, where the picture stands in its place.
    fn masked(at: Point, alpha: f32) -> Self {
        Corner {
            to: at,
            from: at,
            alpha,
            light: 1.0,
        }
    }

    /// The corner `k` of the way from this one to `other`.
    fn towards(self, other: Corner, k: f64) -> Self {
        let on = |a: Point, b: Point| Point::new(a.x + (b.x - a.x) * k, a.y + (b.y - a.y) * k);
        let share = |a: f32, b: f32| a + (b - a) * k as f32;
        Corner {
            to: on(self.to, other.to),
            from: on(self.from, other.from),
            alpha: share(self.alpha, other.alpha),
            light: share(self.light, other.light),
        }
    }
}

/// A picture's triangles in the space of the group that holds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Cover {
    pub corners: Vec<Corner>,
    /// The triangles by their corners, in the order they are drawn.
    pub triangles: Vec<[u32; 3]>,
    /// Whether the edges stand on whole device pixels ([`EdgeMode::Crisp`]).
    pub crisp: bool,
    /// The rectangle past which the mask shows nothing, where triangles reach past it.
    pub cut: Option<PageRect>,
}

impl Cover {
    /// `mask` as triangles; `None` for one that is not an alpha mask of straight-edged paths
    /// filled with one colour or a linear gradient, or of one rectangle filled with a radial
    /// gradient about its focus.
    pub(crate) fn of_mask(mask: &Mask) -> Option<Self> {
        if mask.kind != MaskKind::Alpha {
            return None;
        }
        let mut cover = Cover::default();
        let mut edges = None;
        for item in &mask.items {
            cover.add(item, Affine::IDENTITY, &mut edges)?;
        }
        cover.crisp = edges == Some(EdgeMode::Crisp);
        (cover.triangles.len() <= MOST_TRIANGLES).then_some(cover)
    }

    /// The cells of `warp` as triangles, and its source as the item whose picture they show;
    /// `None` for one that reads its source past `page`, where a layer's picture ends, and for a
    /// solid, which has no cells: its planes hide one another.
    pub(crate) fn of_warp(warp: &Warp, page: PageRect) -> Option<(Self, Item)> {
        let area = warp.area();
        let past = |a: f64, b: f64| a > b + NEAR;
        if warp.cells().is_empty()
            || past(page.x, area.x)
            || past(page.y, area.y)
            || past(area.right(), page.right())
            || past(area.bottom(), page.bottom())
        {
            return None;
        }
        let mut cover = Cover::default();
        for cell in warp.cells() {
            let first = cover.corners.len() as u32;
            let light = (1.0 - cell.shade) as f32;
            let corners = cell.to.iter().zip(&cell.from);
            cover.corners.extend(corners.map(|(to, from)| Corner {
                to: *to,
                from: *from,
                alpha: 1.0,
                light,
            }));
            cover.triangles.push([first, first + 1, first + 2]);
        }
        Some((cover, Item::Group(warp.source().clone())))
    }

    /// The triangles over the part `cut` of the picture's space, where the picture has pixels: one
    /// that reads past it is cut there, so no pixel of the picture's edge is drawn on beyond it.
    pub(crate) fn within(&self, cut: PageRect) -> (Vec<Corner>, Vec<[u32; 3]>) {
        let past = |c: &Corner| {
            cut.x - c.from.x > NEAR
                || cut.y - c.from.y > NEAR
                || c.from.x - cut.right() > NEAR
                || c.from.y - cut.bottom() > NEAR
        };
        if !self.corners.iter().any(past) {
            return (self.corners.clone(), self.triangles.clone());
        }
        let mut out = Cover::default();
        for t in &self.triangles {
            let corners = t.map(|i| self.corners[i as usize]);
            if !corners.iter().any(past) {
                out.fan(corners.into_iter());
                continue;
            }
            let left = cut_at(&corners, &|c| c.from.x - cut.x);
            let right = cut_at(&left, &|c| cut.right() - c.from.x);
            let below = cut_at(&right, &|c| c.from.y - cut.y);
            out.fan(cut_at(&below, &|c| cut.bottom() - c.from.y).into_iter());
        }
        (out.corners, out.triangles)
    }

    /// Adds what `item` draws in the space `at` maps to the mask's; `edges` is how the items
    /// before it draw their edges.
    fn add(&mut self, item: &Item, at: Affine, edges: &mut Option<EdgeMode>) -> Option<()> {
        // What reaches past a cut would need it for itself alone.
        if self.cut.is_some() {
            return None;
        }
        let path = match item {
            Item::Group(g) => {
                if !bare(g) || g.compose != Compose::Over {
                    return None;
                }
                let at = at.then(g.transform);
                if g.adds() {
                    let parts = added_parts(g)?;
                    return parts.iter().try_for_each(|p| self.add(p, at, edges));
                }
                return g.items.iter().try_for_each(|i| self.add(i, at, edges));
            }
            Item::Path(path) if path.stroke.is_none() => path,
            _ => return None,
        };
        if edges.is_some_and(|e| e != path.edges) {
            return None;
        }
        *edges = Some(path.edges);
        match &path.fill.as_ref()?.paint {
            Paint::Solid(colour) => {
                let parts = parts_of(&path.path)?;
                if !apart(&parts) {
                    return None;
                }
                let alpha = colour.alpha.clamp(0.0, 1.0) as f32;
                for part in &parts {
                    self.fan(part.iter().map(|p| Corner::masked(at.apply(*p), alpha)));
                }
                Some(())
            }
            Paint::Linear(gradient) => {
                let parts = parts_of(&path.path)?;
                let [part] = parts.as_slice() else {
                    return None;
                };
                self.linear(part, gradient, at)
            }
            Paint::Radial(gradient) => {
                if !self.triangles.is_empty() || !at.is_axis_aligned() {
                    return None;
                }
                self.radial(rect_of(&path.path)?, gradient, at)
            }
            _ => None,
        }
    }

    /// The triangles of the outline `corners`, each from its first corner; nothing of one no
    /// corner of which shows.
    fn fan(&mut self, corners: impl Iterator<Item = Corner>) {
        let first = self.corners.len();
        self.corners.extend(corners);
        let added = &self.corners[first..];
        if added.len() < 3 || added.iter().all(|c| c.alpha <= 0.0) {
            self.corners.truncate(first);
            return;
        }
        let (first, count) = (first as u32, added.len() as u32);
        self.triangles
            .extend((1..count - 1).map(|k| [first, first + k, first + k + 1]));
    }

    /// The convex outline `part` filled with `gradient`: cut across the gradient's line at each
    /// stop, between which its alpha changes evenly.
    fn linear(&mut self, part: &[Point], gradient: &LinearGradient, at: Affine) -> Option<()> {
        if gradient.spread != Spread::Pad || gradient.transform != Affine::IDENTITY || !convex(part)
        {
            return None;
        }
        let along = (
            gradient.end.x - gradient.start.x,
            gradient.end.y - gradient.start.y,
        );
        let length = along.0 * along.0 + along.1 * along.1;
        if length <= 0.0 {
            return None;
        }
        let offset = |p: &Point| {
            ((p.x - gradient.start.x) * along.0 + (p.y - gradient.start.y) * along.1) / length
        };
        for band in bands(gradient.stops.as_slice()) {
            let inside = between(part, &offset, band.from, band.to);
            self.fan(
                inside
                    .iter()
                    .map(|p| Corner::masked(at.apply(*p), band.alpha(offset(p)))),
            );
        }
        Some(())
    }

    /// The rectangle `area` filled with `gradient`: rings about its centre from stop to stop, cut
    /// to the rectangle.
    fn radial(&mut self, area: PageRect, gradient: &RadialGradient, at: Affine) -> Option<()> {
        let centre = gradient.center();
        if gradient.spread != Spread::Pad
            || gradient.transform != Affine::IDENTITY
            || gradient.focus() != centre
            || gradient.focus_radius() != 0.0
        {
            return None;
        }
        // The farthest corner, in the gradient's radius, and past it by what a chord falls short.
        let far = area
            .corners()
            .iter()
            .map(|c| libm::hypot(c.x - centre.x, c.y - centre.y))
            .fold(0.0, f64::max)
            / gradient.radius()
            * 1.01;
        let on = |offset: f64, k: u32| {
            let turn = f64::from(k % CIRCLE_PIECES) / f64::from(CIRCLE_PIECES);
            let (sin, cos) = libm::sincos(turn * std::f64::consts::TAU);
            let r = offset * gradient.radius();
            at.apply(Point::new(centre.x + r * cos, centre.y + r * sin))
        };
        for band in bands(gradient.stops.as_slice()) {
            let (from, to) = (band.from.max(0.0), band.to.min(far));
            if to <= from {
                continue;
            }
            let (inner, outer) = (band.alpha(from), band.alpha(to));
            if from == 0.0 {
                let ring = (0..=CIRCLE_PIECES).map(|k| Corner::masked(on(to, k), outer));
                let middle = Corner::masked(at.apply(centre), inner);
                self.fan(std::iter::once(middle).chain(ring));
                continue;
            }
            for k in 0..CIRCLE_PIECES {
                self.fan(
                    [
                        (on(from, k), inner),
                        (on(to, k), outer),
                        (on(to, k + 1), outer),
                        (on(from, k + 1), inner),
                    ]
                    .into_iter()
                    .map(|(p, alpha)| Corner::masked(p, alpha)),
                );
            }
        }
        self.cut = Some(at.covering(area));
        Some(())
    }
}

/// The part of a gradient between two stops, or past one of its ends.
struct Band {
    from: f64,
    to: f64,
    /// The alphas at `from` and `to`.
    ends: (f32, f32),
}

impl Band {
    /// The alpha at `offset`, which lies in the band.
    fn alpha(&self, offset: f64) -> f32 {
        let (a, b) = self.ends;
        // Past an end of the gradient the alpha stays.
        if a == b || !self.from.is_finite() || !self.to.is_finite() {
            return if self.from.is_finite() { a } else { b };
        }
        let k = ((offset - self.from) / (self.to - self.from)).clamp(0.0, 1.0) as f32;
        a + (b - a) * k
    }
}

/// The bands `stops` cut a gradient into whose ends carry on, but for the ones that show nothing.
fn bands(stops: &[GradientStop]) -> Vec<Band> {
    let alpha = |s: &GradientStop| s.color.alpha.clamp(0.0, 1.0) as f32;
    let (Some(first), Some(last)) = (stops.first(), stops.last()) else {
        return Vec::new();
    };
    let before = Band {
        from: f64::NEG_INFINITY,
        to: first.offset,
        ends: (alpha(first), alpha(first)),
    };
    let after = Band {
        from: last.offset,
        to: f64::INFINITY,
        ends: (alpha(last), alpha(last)),
    };
    let inside = stops.windows(2).map(|w| Band {
        from: w[0].offset,
        to: w[1].offset,
        ends: (alpha(&w[0]), alpha(&w[1])),
    });
    std::iter::once(before)
        .chain(inside)
        .chain(std::iter::once(after))
        .filter(|b| b.to > b.from && (b.ends.0 > 0.0 || b.ends.1 > 0.0))
        .collect()
}

/// The part of the convex outline `part` where `offset` lies from `from` to `to`.
fn between(part: &[Point], offset: &dyn Fn(&Point) -> f64, from: f64, to: f64) -> Vec<Point> {
    let part: Vec<Corner> = part.iter().map(|p| Corner::masked(*p, 1.0)).collect();
    let above = cut_at(&part, &|c| offset(&c.to) - from);
    let inside = cut_at(&above, &|c| to - offset(&c.to));
    inside.iter().map(|c| c.to).collect()
}

/// The part of the convex outline `part` where `inside`, which changes evenly over the plane, is
/// not negative.
fn cut_at(part: &[Corner], inside: &dyn Fn(&Corner) -> f64) -> Vec<Corner> {
    let mut out = Vec::with_capacity(part.len() + 1);
    for (k, corner) in part.iter().enumerate() {
        let next = &part[(k + 1) % part.len()];
        let (a, b) = (inside(corner), inside(next));
        if a >= 0.0 {
            out.push(*corner);
        }
        if (a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0) {
            out.push(corner.towards(*next, a / (a - b)));
        }
    }
    out
}

/// The closed outlines of `path`; `None` when one is curved.
fn parts_of(path: &Path) -> Option<Vec<Vec<Point>>> {
    let mut parts: Vec<Vec<Point>> = Vec::new();
    for el in path.elements() {
        match el {
            PathEl::MoveTo(p) => parts.push(vec![*p]),
            PathEl::LineTo(p) => {
                let part = parts.last_mut()?;
                if part.last() != Some(p) {
                    part.push(*p);
                }
            }
            PathEl::Close => {}
            PathEl::QuadTo(..) | PathEl::CubicTo(..) => return None,
        }
    }
    for part in &mut parts {
        if part.len() > 1 && part.first() == part.last() {
            part.pop();
        }
    }
    parts.retain(|p| p.len() > 2);
    Some(parts)
}

/// Whether the outline `part` turns one way all round, once.
fn convex(part: &[Point]) -> bool {
    let n = part.len();
    let turns = |sign: f64| {
        (0..n).all(|k| {
            let (a, b, c) = (part[k], part[(k + 1) % n], part[(k + 2) % n]);
            sign * ((b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x)) >= -NEAR
        })
    };
    // An outline that winds round twice turns one way too.
    (turns(1.0) || turns(-1.0)) && sweep(part).is_some()
}

/// The turn the outline `part` sweeps seen from its first corner, as where it starts and how far
/// it goes, in radians; `None` when it goes back on itself or past one whole turn, so the
/// triangles from that corner would lie over one another.
fn sweep(part: &[Point]) -> Option<(f64, f64)> {
    let eye = part.first()?;
    let rays: Vec<(f64, f64)> = part[1..]
        .iter()
        .map(|p| (p.x - eye.x, p.y - eye.y))
        .collect();
    let mut total = 0.0_f64;
    for pair in rays.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let turn = libm::atan2(a.0 * b.1 - a.1 * b.0, a.0 * b.0 + a.1 * b.1);
        if turn * total < 0.0 && turn.abs() > NEAR {
            return None;
        }
        total += turn;
    }
    if total.abs() > std::f64::consts::TAU + NEAR {
        return None;
    }
    let first = rays.first()?;
    let start = libm::atan2(first.1, first.0);
    Some(if total < 0.0 {
        (start + total, -total)
    } else {
        (start, total)
    })
}

/// Whether `group` only holds its items: it does not cut, mask, filter or fade them.
fn bare(group: &Group) -> bool {
    group.clip.is_none()
        && group.mask.is_none()
        && group.filter.is_none()
        && group.opacity == Opacity::OPAQUE
}

/// What the groups in `group` that are added to one another draw; `None` unless each draws one
/// convex outline in the group's own space and no two of the outlines lie over one another.
fn added_parts(group: &Group) -> Option<Vec<&Item>> {
    let mut outlines: Vec<Vec<Point>> = Vec::new();
    let mut parts = Vec::new();
    for item in &group.items {
        let Item::Group(part) = item else {
            return None;
        };
        let [drawn @ Item::Path(path)] = part.items.as_slice() else {
            return None;
        };
        if !bare(part) || part.compose != Compose::Plus || part.transform != Affine::IDENTITY {
            return None;
        }
        let [outline] = <[Vec<Point>; 1]>::try_from(parts_of(&path.path)?).ok()?;
        if !convex(&outline) || outlines.iter().any(|o| !beside(o, &outline)) {
            return None;
        }
        outlines.push(outline);
        parts.push(drawn);
    }
    Some(parts)
}

/// Whether the convex outlines `a` and `b` share no more than an edge: one of them has a side the
/// other lies past.
fn beside(a: &[Point], b: &[Point]) -> bool {
    let past = |of: &[Point], other: &[Point]| {
        let sides = || of.iter().zip(of.iter().cycle().skip(1));
        // On which side of a line from `p` to `q` a point lies, and on which the outline does.
        let side =
            |p: &Point, q: &Point, r: &Point| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
        let round: f64 = sides().map(|(p, q)| p.x * q.y - p.y * q.x).sum();
        sides().any(|(p, q)| other.iter().all(|r| side(p, q, r) * round.signum() <= NEAR))
    };
    past(a, b) || past(b, a)
}

/// Whether the outlines `parts` of one path do not lie over one another, as far as is told: one
/// alone, rectangles in rows, or sectors about one point.
fn apart(parts: &[Vec<Point>]) -> bool {
    let Some(sweeps) = parts.iter().map(|p| sweep(p)).collect::<Option<Vec<_>>>() else {
        return false;
    };
    if parts.len() < 2 {
        return true;
    }
    if let Some(rects) = parts.iter().map(|p| square(p)).collect::<Option<Vec<_>>>() {
        return in_rows(rects);
    }
    parts.iter().all(|p| p[0] == parts[0][0]) && about_one_point(sweeps)
}

/// Whether `rects` stand in rows, no two of them over one another.
fn in_rows(mut rects: Vec<PageRect>) -> bool {
    rects.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    rects.windows(2).all(|w| {
        let (a, b) = (w[0], w[1]);
        let beside = (a.y - b.y).abs() < NEAR
            && (a.bottom() - b.bottom()).abs() < NEAR
            && a.right() <= b.x + NEAR;
        beside || a.bottom() <= b.y + NEAR
    })
}

/// Whether sectors about one point, each by its start and its width, share no direction.
fn about_one_point(mut sweeps: Vec<(f64, f64)>) -> bool {
    let turn = std::f64::consts::TAU;
    for s in &mut sweeps {
        s.0 = s.0.rem_euclid(turn);
    }
    sweeps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let round = sweeps.first().map(|f| (f.0 + turn, f.1));
    sweeps
        .iter()
        .zip(sweeps.iter().skip(1).chain(round.iter()))
        .all(|(a, b)| a.0 + a.1 <= b.0 + NEAR)
}

/// The rectangle `path` outlines, when it is one standing square to its axes.
pub(crate) fn rect_of(path: &Path) -> Option<PageRect> {
    let bounds = path.control_bounds();
    let corners = bounds.corners();
    let on = |p: &Point| {
        corners
            .iter()
            .any(|c| (c.x - p.x).abs() < NEAR && (c.y - p.y).abs() < NEAR)
    };
    let mut points = 0;
    for el in path.elements() {
        match el {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => {
                if !on(p) {
                    return None;
                }
                points += 1;
            }
            PathEl::Close => {}
            PathEl::QuadTo(..) | PathEl::CubicTo(..) => return None,
        }
    }
    (4..=5).contains(&points).then_some(bounds)
}

/// The rectangle the outline `part` is, when it stands square to the axes.
fn square(part: &[Point]) -> Option<PageRect> {
    let bounds = PageRect::covering(part.iter().copied())?;
    let corners = bounds.corners();
    (part.len() == 4
        && corners.iter().all(|c| {
            part.iter()
                .any(|p| (c.x - p.x).abs() < NEAR && (c.y - p.y).abs() < NEAR)
        }))
    .then_some(bounds)
}
