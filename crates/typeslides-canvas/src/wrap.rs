//! What the screen composes on a layer's picture ([`Wrap`]): the groups the playback wraps around
//! what it moves, fades, cuts and masks, read off the display list ([`unwrap`]) and drawn as a mesh
//! of the picture ([`wrapped_mesh`]), so a frame that changes only them rasterises nothing.

use egui::epaint::Vertex;
use egui::{Color32, Mesh, Rect, TextureId, Vec2, pos2};
use typecore_draw::{
    Affine, Fill, GradientStop, Group, Item, Mask, MaskKind, Opacity, Paint, Point,
    Rect as PageRect, Spread,
};

use crate::cover::{Cover, rect_of};

/// What a layer's wrapping groups do that the screen composes on the picture of what they
/// wrap: the map from the picture's slide px to the slide's, its opacity, the rectangle of the
/// slide it is cut to, the soft edge a wipe or a split masks it with, and any other mask of a
/// change between slides, or the planes it lays a slide on, as triangles.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wrap {
    pub at: Affine,
    pub opacity: f32,
    pub clip: Option<PageRect>,
    pub ramp: Option<Ramp>,
    pub cover: Option<Cover>,
}

/// A mask whose alpha changes along one axis of the picture alone, as a wipe's and a split's
/// do: offset 0 at `from` and 1 at `to` along x (`across`) or y, in the picture's slide px,
/// and the alphas at the offsets `stops` names, in order, the ends carried on past them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ramp {
    pub across: bool,
    from: f64,
    to: f64,
    stops: Vec<(f64, f32)>,
}

impl Ramp {
    /// The alpha at `x` along the axis: coming from below (`after` false) or from above, so a
    /// hard edge (two stops at one offset) has each side's alpha.
    pub(crate) fn alpha(&self, x: f64, after: bool) -> f32 {
        let span = self.to - self.from;
        let t = if span == 0.0 {
            0.0
        } else {
            (x - self.from) / span
        };
        let Some(first) = self.stops.first() else {
            return 0.0;
        };
        let last = self.stops[self.stops.len() - 1];
        if t < first.0 || (t == first.0 && !after) {
            return first.1;
        }
        if t > last.0 || (t == last.0 && after) {
            return last.1;
        }
        for w in self.stops.windows(2) {
            let (a, b) = (w[0], w[1]);
            let inside = if after {
                t >= a.0 && t < b.0
            } else {
                t > a.0 && t <= b.0
            };
            if inside {
                let k = ((t - a.0) / (b.0 - a.0)) as f32;
                return a.1 + (b.1 - a.1) * k;
            }
        }
        last.1
    }

    /// Where along the axis the alpha's slope changes, in the picture's slide px.
    fn breaks(&self) -> impl Iterator<Item = f64> + '_ {
        self.stops
            .iter()
            .map(|(o, _)| self.from + (self.to - self.from) * o)
    }
}

/// The picture `texture`, cut from the slide's unit rectangle `cut`, moved and faded by
/// `wrap` and placed on the screen rectangle `rect` of a slide `size` px at `scale` device pixels a
/// slide px: one quad, a strip of quads along a ramp, or the triangles of a cover, each corner's
/// alpha the mask's there.
pub(crate) fn wrapped_mesh(
    texture: TextureId,
    cut: Rect,
    wrap: &Wrap,
    size: (f64, f64),
    scale: f64,
    rect: Rect,
) -> Mesh {
    let (w, h) = size;
    let (x0, y0) = (f64::from(cut.min.x) * w, f64::from(cut.min.y) * h);
    let (x1, y1) = (f64::from(cut.max.x) * w, f64::from(cut.max.y) * h);
    let (lo, hi) = match &wrap.ramp {
        Some(r) if r.across => (x0, x1),
        Some(_) => (y0, y1),
        None => (x0, x1),
    };
    let mut cuts = vec![lo, hi];
    if let Some(ramp) = &wrap.ramp {
        cuts.extend(ramp.breaks().filter(|x| *x > lo && *x < hi));
        cuts.sort_by(f64::total_cmp);
    }
    let on_screen = |x: f64, y: f64| {
        let p = wrap.at.apply(Point::new(x, y));
        rect.lerp_inside(Vec2::new((p.x / w) as f32, (p.y / h) as f32))
    };
    let lit = |alpha: f32, light: f32| {
        let a = wrap.opacity.clamp(0.0, 1.0) * alpha.clamp(0.0, 1.0) * 255.0;
        let c = (a * light.clamp(0.0, 1.0)).round() as u8;
        Color32::from_rgba_premultiplied(c, c, c, a.round() as u8)
    };
    let tint = |alpha: f32| lit(alpha, 1.0);
    let on_picture = |x: f64, y: f64| {
        pos2(
            ((x - x0) / (x1 - x0).max(f64::MIN_POSITIVE)) as f32,
            ((y - y0) / (y1 - y0).max(f64::MIN_POSITIVE)) as f32,
        )
    };
    let place = |x: f64, y: f64, color: Color32| Vertex {
        pos: on_screen(x, y),
        uv: on_picture(x, y),
        color,
    };
    let mut mesh = Mesh::with_texture(texture);
    if let Some(cover) = &wrap.cover {
        // A crisp edge stands on the nearest whole device pixel, as the backend draws it.
        let on = |v: f64| match cover.crisp {
            true => (v * scale).round() / scale,
            false => v,
        };
        let (corners, triangles) = cover.within(PageRect::new(x0, y0, x1 - x0, y1 - y0));
        mesh.vertices.extend(corners.iter().map(|c| Vertex {
            pos: on_screen(on(c.to.x), on(c.to.y)),
            uv: on_picture(on(c.from.x), on(c.from.y)),
            color: lit(c.alpha, c.light),
        }));
        for [a, b, c] in triangles {
            mesh.add_triangle(a, b, c);
        }
        return mesh;
    }
    for pair in cuts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b <= a && cuts.len() > 2 {
            continue;
        }
        let (start, end) = match &wrap.ramp {
            Some(r) => (tint(r.alpha(a, true)), tint(r.alpha(b, false))),
            None => (tint(1.0), tint(1.0)),
        };
        let across = wrap.ramp.as_ref().is_none_or(|r| r.across);
        // The quad's corners from `a` to `b` along the axis, the whole picture the other way.
        let corners = if across {
            [(a, y0, start), (b, y0, end), (b, y1, end), (a, y1, start)]
        } else {
            [(x0, a, start), (x1, a, start), (x1, b, end), (x0, b, end)]
        };
        let base = mesh.vertices.len() as u32;
        mesh.vertices
            .extend(corners.map(|(x, y, color)| place(x, y, color)));
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    mesh
}

/// `item` as wrapping groups around what they draw: groups of the playback's own (no key) with
/// no filter, link or snap, whose transforms, opacities, clips standing square to the slide
/// and one mask that is a [`Ramp`] fold into one `Wrap`, and for the whole slides a change between
/// two on the page `change` shows, one that is a [`Cover`], or the warp they are laid on. What they
/// draw is the item inside a chain of one-item groups, or the innermost group itself without its
/// transform, opacity, clip and mask when it holds several items (a whole slide a transition
/// moves, fades or wipes). `None` when `item` is no such group, a clip is not a rectangle standing square to
/// the slide, or a group below the masked one moves what it masks.
pub(crate) fn unwrap(item: &Item, change: Option<PageRect>) -> Option<(Wrap, Item)> {
    let mut wrap = Wrap {
        at: Affine::IDENTITY,
        opacity: 1.0,
        clip: None,
        ramp: None,
        cover: None,
    };
    // The map of the masked group's space, which the picture's must stay.
    let mut masked_at = None;
    let mut inner = item;
    let mut depth = 0;
    while let Item::Group(group) = inner {
        if !plain(group) || (group.items.len() != 1 && still(group)) {
            break;
        }
        // A second mask, and one that is neither a ramp nor a cover, is drawn into the picture,
        // with what it masks.
        let at = wrap.at.then(group.transform);
        let (ramp, cover) = match &group.mask {
            Some(_) if wrap.ramp.is_some() || wrap.cover.is_some() => break,
            Some(mask) => match ramp_of(mask) {
                Some(ramp) => (Some(ramp), None),
                None if change.is_some() && at.is_axis_aligned() => match Cover::of_mask(mask) {
                    Some(cover) => (None, Some(cover)),
                    None => break,
                },
                None => break,
            },
            None => (None, None),
        };
        if let Some(clip) = &group.clip {
            let cut = rect_of(&clip.path).filter(|_| at.is_axis_aligned())?;
            let cut = at.covering(cut);
            wrap.clip = Some(match wrap.clip {
                Some(c) => intersection(c, cut)?,
                None => cut,
            });
        }
        let cut = match (&ramp, &cover) {
            (Some((_, cut)), _) => Some(*cut),
            (None, Some(cover)) => cover.cut,
            (None, None) => None,
        };
        if ramp.is_some() || cover.is_some() {
            wrap.ramp = ramp.map(|(ramp, _)| ramp);
            wrap.cover = cover;
            masked_at = Some(at);
        }
        if let Some(cut) = cut {
            // Past the mask's rectangle the mask shows nothing.
            let cut = at.covering(cut);
            wrap.clip = Some(match wrap.clip {
                Some(c) => intersection(c, cut)?,
                None => cut,
            });
        }
        wrap.at = at;
        wrap.opacity *= group.opacity.get() as f32;
        depth += 1;
        if group.items.len() != 1 {
            let mut core = group.clone();
            core.transform = Affine::IDENTITY;
            core.opacity = Opacity::OPAQUE;
            core.clip = None;
            core.mask = None;
            if masked_at.is_some_and(|a| a != wrap.at) {
                return None;
            }
            return Some((wrap, Item::Group(core)));
        }
        inner = &group.items[0];
    }
    if masked_at.is_some_and(|a| a != wrap.at) {
        return None;
    }
    if let (Item::Warp(warp), Some(page), None) = (inner, change, masked_at)
        && let Some((cover, source)) = Cover::of_warp(warp, page)
    {
        wrap.cover = Some(cover);
        return Some((wrap, source));
    }
    (depth > 0).then(|| (wrap, inner.clone()))
}

/// What the picture of `item`, a whole slide in a change on `page`, holds: what is inside its wrapping
/// groups, or the item itself where it only holds the slide's items, as in the change's first moment.
pub(crate) fn pictured(item: &Item, page: PageRect) -> Option<Item> {
    match (unwrap(item, Some(page)), item) {
        (Some((_, inner)), _) => Some(inner),
        (None, Item::Group(group)) if plain(group) && still(group) => Some(item.clone()),
        _ => None,
    }
}

/// Whether `group` is one of the playback's own around what it draws.
fn plain(group: &Group) -> bool {
    group.key.is_none() && group.filter.is_none() && group.link.is_none() && group.snap.is_none()
}

/// Whether `group` draws its items where and as they are.
fn still(group: &Group) -> bool {
    group.transform == Affine::IDENTITY
        && group.opacity == Opacity::OPAQUE
        && group.clip.is_none()
        && group.mask.is_none()
}

/// `mask` as a [`Ramp`] in its group's space and the rectangle past which it shows nothing:
/// one rectangle standing square to the axes (in groups that only move or scale it), filled
/// white with a linear gradient along x or y whose ends carry on. A mask that draws nothing
/// is a ramp of alpha 0. `None` for any other mask.
fn ramp_of(mask: &Mask) -> Option<(Ramp, PageRect)> {
    let Some(mut item) = (match mask.items.as_slice() {
        [] => None,
        [item] => Some(item),
        _ => return None,
    }) else {
        let ramp = Ramp {
            across: true,
            from: 0.0,
            to: 1.0,
            stops: vec![(0.0, 0.0)],
        };
        return Some((ramp, PageRect::new(0.0, 0.0, 0.0, 0.0)));
    };
    let mut at = Affine::IDENTITY;
    while let Item::Group(g) = item {
        let bare = g.items.len() == 1
            && g.clip.is_none()
            && g.mask.is_none()
            && g.filter.is_none()
            && g.opacity == Opacity::OPAQUE;
        if !bare {
            return None;
        }
        at = at.then(g.transform);
        item = &g.items[0];
    }
    let Item::Path(path) = item else {
        return None;
    };
    let Some(Fill {
        paint: Paint::Linear(gradient),
        ..
    }) = &path.fill
    else {
        return None;
    };
    if path.stroke.is_some() || gradient.spread != Spread::Pad || !at.is_axis_aligned() {
        return None;
    }
    let cut = at.covering(rect_of(&path.path)?);
    let to_space = at.then(gradient.transform);
    if !to_space.is_axis_aligned() {
        return None;
    }
    let (a, b) = (to_space.apply(gradient.start), to_space.apply(gradient.end));
    let across = (a.y - b.y).abs() < 1e-9;
    if !across && (a.x - b.x).abs() >= 1e-9 {
        return None;
    }
    let white = |c: &GradientStop| {
        let k = c.color.rgb;
        (k.r, k.g, k.b) == (255, 255, 255)
    };
    let stops = gradient.stops.as_slice();
    if mask.kind == MaskKind::Luminance && !stops.iter().all(white) {
        return None;
    }
    let ramp = Ramp {
        across,
        from: if across { a.x } else { a.y },
        to: if across { b.x } else { b.y },
        stops: stops
            .iter()
            .map(|s| (s.offset, s.color.alpha.clamp(0.0, 1.0) as f32))
            .collect(),
    };
    Some((ramp, cut))
}

/// The part two rectangles share; `None` when they share none.
fn intersection(a: PageRect, b: PageRect) -> Option<PageRect> {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let (x1, y1) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (x1 > x0 && y1 > y0).then(|| PageRect::new(x0, y0, x1 - x0, y1 - y0))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use typecore_color::{ResolvedColor, Rgb};
    use typecore_draw::{
        Compose, DisplayList, FillRule, Path, PathEl, PathItem, Plane, PlaneOutline, PlanePaint,
        Sight, Solid, Warp, WarpCell,
    };
    use typeslides_playback::transition::{Toward, Transition, transition};
    use typeslides_playback::{Frame, TransitionKind};

    use super::*;

    /// A slide of one colour.
    fn filled(w: f64, h: f64, rgb: (u8, u8, u8)) -> Frame {
        let mut list = DisplayList::new(w, h).unwrap();
        list.items.push(Item::Path(PathItem::filled(
            Path::rect(PageRect::new(0.0, 0.0, w, h)).unwrap(),
            Fill {
                paint: Paint::Solid(ResolvedColor::opaque(Rgb::new(rgb.0, rgb.1, rgb.2))),
                rule: FillRule::NonZero,
            },
        )));
        Frame {
            list,
            faces: Vec::new(),
            text_ranges: Vec::new(),
            graphic_parts: Vec::new(),
        }
    }

    /// The screen's pixels in the tests of masks: two a slide px, as on a screen of twice the density.
    const SCREEN: (usize, usize) = (384, 216);

    /// The middle of the pixel (`x`, `y`), a little off it so no edge two parts share runs through it.
    fn middle(x: usize, y: usize) -> (f64, f64) {
        (x as f64 + 0.503, y as f64 + 0.507)
    }

    /// The share of the picture `mesh` shows in each pixel of the screen, of 255: its triangles drawn
    /// one after another, an edge two of them share drawn by one.
    fn shown(mesh: &Mesh) -> Vec<f32> {
        let (w, h) = SCREEN;
        let mut left = vec![1.0_f32; w * h];
        for t in mesh.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize]);
            let all = (b.pos - a.pos).x * (c.pos - a.pos).y - (b.pos - a.pos).y * (c.pos - a.pos).x;
            if all == 0.0 {
                continue;
            }
            let around = Rect::from_points(&[a.pos, b.pos, c.pos]);
            let reach = |from: f32, to: f32, side: usize| {
                from.max(0.0) as usize..(to.ceil().max(0.0) as usize).min(side)
            };
            for y in reach(around.min.y, around.max.y, h) {
                for x in reach(around.min.x, around.max.x, w) {
                    let (cx, cy) = middle(x, y);
                    let p = pos2(cx as f32, cy as f32);
                    let side = |from: &Vertex, to: &Vertex| {
                        let (along, at) = (to.pos - from.pos, p - from.pos);
                        (along.x * at.y - along.y * at.x) / all
                    };
                    let parts = [side(&b, &c), side(&c, &a), side(&a, &b)];
                    if parts.iter().all(|s| *s >= 0.0) {
                        let tints = [a, b, c].map(|v| f32::from(v.color.a()) / 255.0);
                        let alpha: f32 = parts.iter().zip(tints).map(|(s, t)| s * t).sum();
                        left[y * w + x] *= 1.0 - alpha;
                    }
                }
            }
        }
        left.iter().map(|l| (1.0 - l) * 255.0).collect()
    }

    /// A path of a mask in the screen's pixels: its outlines, the map from the screen to its own
    /// space and what fills it there.
    struct Part<'a> {
        outlines: Vec<Vec<Point>>,
        back: Affine,
        paint: &'a Paint,
    }

    impl Part<'_> {
        /// Its alpha at (`x`, `y`): 0 outside its outlines.
        fn alpha(&self, x: f64, y: f64) -> f64 {
            // How often an outline winds round the point.
            let winds = |outline: &Vec<Point>| {
                let next = outline.iter().cycle().skip(1);
                let rounds = outline.iter().zip(next).map(|(a, b)| {
                    let side = (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
                    i32::from(a.y <= y && b.y > y && side > 0.0)
                        - i32::from(a.y > y && b.y <= y && side < 0.0)
                });
                rounds.sum::<i32>()
            };
            if self.outlines.iter().map(winds).sum::<i32>() == 0 {
                return 0.0;
            }
            match self.paint {
                Paint::Solid(colour) => colour.alpha,
                Paint::Linear(gradient) => {
                    let (a, b) = (gradient.start, gradient.end);
                    let (dx, dy) = (b.x - a.x, b.y - a.y);
                    let p = self.back.apply(Point::new(x, y));
                    let on = ((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy);
                    let stops = gradient.stops.as_slice();
                    let after = stops.partition_point(|s| s.offset <= on);
                    let (Some(from), Some(to)) = (stops.get(after.max(1) - 1), stops.last()) else {
                        panic!("a gradient has stops");
                    };
                    let to = stops.get(after).unwrap_or(to);
                    let k = match to.offset > from.offset {
                        true => ((on - from.offset) / (to.offset - from.offset)).clamp(0.0, 1.0),
                        false => 0.0,
                    };
                    from.color.alpha + (to.color.alpha - from.color.alpha) * k
                }
                other => panic!("no paint of a mask with straight edges: {other:?}"),
            }
        }
    }

    /// The paths `items` draw, in the space `at` maps theirs to.
    fn parts_in<'a>(items: &'a [Item], at: Affine, out: &mut Vec<Part<'a>>) {
        for item in items {
            match item {
                Item::Group(g) => parts_in(&g.items, at.then(g.transform), out),
                Item::Path(p) => {
                    let mut outlines: Vec<Vec<Point>> = Vec::new();
                    for el in p.path.elements() {
                        match el {
                            PathEl::MoveTo(to) => outlines.push(vec![at.apply(*to)]),
                            PathEl::LineTo(to) => outlines.last_mut().unwrap().push(at.apply(*to)),
                            PathEl::Close => {}
                            curve => panic!("a part of a mask is straight: {curve:?}"),
                        }
                    }
                    out.push(Part {
                        outlines,
                        back: at.inverse().unwrap(),
                        paint: &p.fill.as_ref().unwrap().paint,
                    });
                }
                other => panic!("no part of a mask: {other:?}"),
            }
        }
    }

    /// How many outlines of `parts` have an edge that runs through each pixel of the screen.
    fn crossings(parts: &[Part<'_>]) -> Vec<u32> {
        let (w, h) = SCREEN;
        let mut out = vec![0_u32; w * h];
        for outline in parts.iter().flat_map(|p| &p.outlines) {
            let mut crossed = BTreeSet::new();
            for (k, a) in outline.iter().enumerate() {
                let b = outline[(k + 1) % outline.len()];
                for y in 0..h {
                    // Where the edge is inside the row of pixels, then the pixels it takes there.
                    let row = (y as f64 + 1e-6, y as f64 + 1.0 - 1e-6);
                    let Some((from, to)) = inside((a.y, b.y), row) else {
                        continue;
                    };
                    let on = |k: f64| a.x + (b.x - a.x) * k;
                    let (x0, x1) = (on(from).min(on(to)) + 1e-6, on(from).max(on(to)) - 1e-6);
                    if x1 < 0.0 || x0 >= w as f64 {
                        continue;
                    }
                    // An edge along the border of two columns runs through neither.
                    if x1 < x0 && (x0 - x0.round()).abs() < 1e-5 {
                        continue;
                    }
                    let last = (x1.max(x0) as usize).min(w - 1);
                    crossed.extend((x0.max(0.0) as usize..=last).map(|x| y * w + x));
                }
            }
            for pixel in crossed {
                out[pixel] += 1;
            }
        }
        out
    }

    /// The share of the way from `ends.0` to `ends.1` that lies inside `band`.
    fn inside(ends: (f64, f64), band: (f64, f64)) -> Option<(f64, f64)> {
        let (a, b) = ends;
        if a == b {
            return (a > band.0 && a < band.1).then_some((0.0, 1.0));
        }
        let (p, q) = ((band.0 - a) / (b - a), (band.1 - a) / (b - a));
        let (from, to) = (p.min(q).max(0.0), p.max(q).min(1.0));
        (from < to).then_some((from, to))
    }

    /// The group in the chain `item` that is masked, with the map of its space.
    fn masked(item: &Item) -> (&Mask, Affine) {
        let (mut item, mut at) = (item, Affine::IDENTITY);
        while let Item::Group(g) = item {
            at = at.then(g.transform);
            match &g.mask {
                Some(mask) => return (mask, at),
                None => item = &g.items[0],
            }
        }
        panic!("nothing is masked");
    }

    /// `item` with the part `n` of its mask a pixel of the screen to the right and one down, so an
    /// edge of either direction leaves its place.
    fn part_moved(item: &Item, n: usize) -> Item {
        let mut moved = item.clone();
        let mut inner = &mut moved;
        while let Item::Group(g) = inner {
            if let Some(mask) = &mut g.mask {
                let [Item::Group(unit)] = mask.items.as_mut_slice() else {
                    panic!("the parts stand in the unit square");
                };
                let by = Affine::translate(1.0 / SCREEN.0 as f64, 1.0 / SCREEN.1 as f64);
                unit.items[n] = match unit.items[n].clone() {
                    Item::Group(mut part) => {
                        part.transform = by.then(part.transform);
                        Item::Group(part)
                    }
                    part => {
                        let mut part = Group::new(vec![part]);
                        part.transform = by;
                        Item::Group(part)
                    }
                };
                return moved;
            }
            inner = &mut g.items[0];
        }
        panic!("nothing is masked");
    }

    /// What the triangles of a masked slide show against its mask.
    #[derive(Debug, Default)]
    struct Compared {
        /// The pixels that show something else, and the first of them: where, what the triangles
        /// show and what they should, of 255.
        wrong: usize,
        first: Option<(usize, usize, f32, f32)>,
        /// The pixels edges of two parts run through which the backend, smoothing the edge of each
        /// part by itself, shows more than `most` from the triangles.
        smoothed: usize,
    }

    /// Compares every `step`th pixel, either way, of `composed` as the screen draws it with the mask
    /// of `incoming`. Every pixel is held to `flat` levels of 255 from what the mask's parts have at
    /// the pixel's middle, by their outlines and gradients, and to what the backend draws: `flat`
    /// where no edge runs through it and `most` where one part's does. Where edges of two parts run,
    /// the backend's pixel is a mean over parts smoothed one by one, which no screen that smooths
    /// nothing shows, and the middle alone is held.
    fn compared(
        list: &DisplayList,
        incoming: &Item,
        composed: &Item,
        (flat, most): (f32, f32),
        step: usize,
    ) -> Compared {
        let (w, h) = SCREEN;
        let twice = Affine::scale(2.0, 2.0);
        let one = std::slice::from_ref(incoming);
        let drawn =
            typecore_raster::render_items(list, &[], one, twice, w as u32, h as u32).unwrap();
        let drawn = drawn.premultiplied();
        let (wrap, _) = unwrap(composed, Some(list.bounds())).expect("the incoming slide");
        let unit = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let screen = Rect::from_min_max(pos2(0.0, 0.0), pos2(w as f32, h as f32));
        let size = (w as f64 / 2.0, h as f64 / 2.0);
        let mesh = wrapped_mesh(TextureId::default(), unit, &wrap, size, 2.0, screen);
        let composed = shown(&mesh);
        let (mask, at) = masked(incoming);
        // Crisp edges stand on whole pixels, where the backend smooths none; a circle has no
        // straight one, and no two parts.
        let straight = !matches!(mask.items.as_slice(), [Item::Path(p)]
            if p.fill.as_ref().is_some_and(|f| matches!(f.paint, Paint::Radial(_))));
        let mut parts = Vec::new();
        if straight && wrap.cover.as_ref().is_none_or(|c| !c.crisp) {
            parts_in(&mask.items, twice.then(at), &mut parts);
        }
        let crossed = crossings(&parts);
        let mut out = Compared::default();
        for y in (0..h).step_by(step) {
            for x in (0..w).step_by(step) {
                let is = composed[y * w + x];
                let smooth = f32::from(drawn[(y * w + x) * 4 + 3]);
                let (cx, cy) = middle(x, y);
                let left: f64 = parts.iter().map(|p| 1.0 - p.alpha(cx, cy)).product();
                let exact = ((1.0 - left) * 255.0) as f32;
                let mut wants = Vec::new();
                if !parts.is_empty() {
                    wants.push((exact, flat));
                }
                match crossed[y * w + x] {
                    0 => wants.push((smooth, flat)),
                    1 => wants.push((smooth, most)),
                    _ => out.smoothed += usize::from((is - smooth).abs() > most),
                }
                if let Some((want, _)) = wants.iter().find(|(want, by)| (is - want).abs() > *by) {
                    out.wrong += 1;
                    out.first.get_or_insert((x, y, is, *want));
                }
            }
        }
        out
    }

    /// The change `kind` of one second between a blue and a red slide at `t` ms.
    fn change_at(kind: TransitionKind, t: u32) -> DisplayList {
        let (w, h) = (SCREEN.0 as f64 / 2.0, SCREEN.1 as f64 / 2.0);
        let (from, into) = (filled(w, h, (0, 0, 255)), filled(w, h, (255, 0, 0)));
        let change = Transition {
            kind,
            duration: 1000,
            random: false,
        };
        let played = transition(&from, &into, &change, t).unwrap();
        played.frame.list.clone()
    }

    #[test]
    fn the_shapes_of_a_change_composed_from_its_picture_show_what_their_masks_show() {
        // How far a pixel may differ, in levels of 255, without an edge in it and with one part's:
        // the screen draws no edge smooth, so a step of a wedge or a wheel shows there in full.
        for (kind, levels, step) in [
            (TransitionKind::Dissolve, (2.0, 2.0), 3),
            (TransitionKind::Circle, (4.0, 4.0), 3),
            (TransitionKind::Diamond, (4.0, 4.0), 3),
            (TransitionKind::Plus, (4.0, 4.0), 1),
            (TransitionKind::Strips(Toward::RightDown), (4.0, 4.0), 3),
            (TransitionKind::Strips(Toward::LeftUp), (4.0, 4.0), 3),
            (TransitionKind::Wedge, (4.0, 24.0), 3),
            (TransitionKind::Wheel(1), (4.0, 24.0), 3),
            (TransitionKind::Wheel(4), (4.0, 24.0), 3),
            (TransitionKind::WheelReverse(1), (4.0, 24.0), 3),
        ] {
            for t in [150, 500, 850] {
                let list = change_at(kind, t);
                let incoming = &list.items[1];
                assert!(
                    unwrap(incoming, None).is_none_or(|(w, _)| w.cover.is_none()),
                    "only a change between slides takes a cover"
                );
                let (wrap, inner) =
                    unwrap(incoming, Some(list.bounds())).expect("the incoming slide");
                assert!(
                    wrap.cover.is_some() || wrap.ramp.is_some(),
                    "{kind:?} at {t} ms is drawn into its picture"
                );
                assert_eq!(
                    first_colour(&inner),
                    Some((255, 0, 0)),
                    "the picture is the slide that comes, without its mask"
                );
                let found = compared(&list, incoming, incoming, levels, step);
                println!("{kind:?} at {t} ms: {found:?}");
                assert_eq!(found.wrong, 0, "{kind:?} at {t} ms: {found:?}");
                // Only sectors laid over one another have steps the backend smooths: parts side by
                // side show in a pixel they share what the mask does there.
                assert!(
                    levels.1 > levels.0 || found.smoothed == 0,
                    "{kind:?} at {t} ms: a line where two parts meet: {found:?}"
                );
            }
        }
    }

    #[test]
    fn a_part_of_a_shape_a_pixel_off_its_place_is_told() {
        let told = |kind: TransitionKind, levels: (f32, f32), step: usize, part: usize| {
            let list = change_at(kind, 500);
            let incoming = &list.items[1];
            let found = compared(&list, &part_moved(incoming, part), incoming, levels, step);
            println!("{kind:?}, part {part} moved: {found:?}");
            assert!(found.wrong > 0, "{kind:?}, part {part} moved: {found:?}");
        };
        for part in 0..8 {
            told(TransitionKind::Plus, (4.0, 4.0), 1, part);
        }
        // A sector half way through the soft edge: the step to the next is the highest there.
        for kind in [
            TransitionKind::Wedge,
            TransitionKind::Wheel(1),
            TransitionKind::Wheel(4),
            TransitionKind::WheelReverse(1),
        ] {
            told(kind, (4.0, 24.0), 1, 12);
        }
    }

    /// The colour of the first path `item` draws.
    fn first_colour(item: &Item) -> Option<(u8, u8, u8)> {
        match item {
            Item::Group(g) => g.items.iter().find_map(first_colour),
            Item::Path(p) => match &p.fill.as_ref()?.paint {
                Paint::Solid(c) => Some((c.rgb.r, c.rgb.g, c.rgb.b)),
                _ => None,
            },
            _ => None,
        }
    }

    /// A slide of `rgb` with a dark square off its middle, so a point of it is told from another.
    fn marked(w: f64, h: f64, rgb: (u8, u8, u8)) -> Frame {
        let mut frame = filled(w, h, rgb);
        let mut square = filled(w / 4.0, h / 3.0, (20, 20, 20)).list.items;
        if let Some(Item::Path(path)) = square.first_mut() {
            let area = PageRect::new(w / 8.0, h / 2.0, w / 4.0, h / 3.0);
            path.path = Path::rect(area).unwrap();
        }
        frame.list.items.append(&mut square);
        frame
    }

    /// Draws `mesh` of the picture `picture`, both `w` by `h` pixels of premultiplied RGBA, over
    /// `onto`: a pixel is the triangle's its middle lies in, and takes the picture's nearest pixel.
    fn draw_over(onto: &mut [f32], mesh: &Mesh, picture: &[u8], (w, h): (usize, usize)) {
        for t in mesh.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize]);
            let all = (b.pos - a.pos).x * (c.pos - a.pos).y - (b.pos - a.pos).y * (c.pos - a.pos).x;
            if all == 0.0 {
                continue;
            }
            let around = Rect::from_points(&[a.pos, b.pos, c.pos]);
            let (x0, x1) = (
                around.min.x.max(0.0) as usize,
                around.max.x.ceil().max(0.0) as usize,
            );
            let (y0, y1) = (
                around.min.y.max(0.0) as usize,
                around.max.y.ceil().max(0.0) as usize,
            );
            for y in y0..y1.min(h) {
                for x in x0..x1.min(w) {
                    let p = pos2(x as f32 + 0.503, y as f32 + 0.507);
                    let side = |p0: &Vertex, p1: &Vertex| {
                        let (along, to) = (p1.pos - p0.pos, p - p0.pos);
                        (along.x * to.y - along.y * to.x) / all
                    };
                    let parts = [side(&b, &c), side(&c, &a), side(&a, &b)];
                    if parts.iter().any(|s| *s < 0.0) {
                        continue;
                    }
                    let mix = |of: &dyn Fn(&Vertex) -> f32| {
                        parts[0] * of(&a) + parts[1] * of(&b) + parts[2] * of(&c)
                    };
                    let (u, v) = (mix(&|v| v.uv.x), mix(&|v| v.uv.y));
                    let px = ((u * w as f32) as usize).min(w - 1);
                    let py = ((v * h as f32) as usize).min(h - 1);
                    let light = mix(&|v| f32::from(v.color.r())) / 255.0;
                    let alpha = mix(&|v| f32::from(v.color.a())) / 255.0;
                    let from = (py * w + px) * 4;
                    let covered = f32::from(picture[from + 3]) / 255.0 * alpha;
                    for channel in 0..3 {
                        let under = &mut onto[(y * w + x) * 3 + channel];
                        *under =
                            f32::from(picture[from + channel]) * light + *under * (1.0 - covered);
                    }
                }
            }
        }
    }

    #[test]
    fn slides_laid_on_planes_are_composed_from_their_pictures_as_the_backend_lays_them() {
        let (w, h) = (192.0_f64, 108.0_f64);
        let (from, into) = (marked(w, h, (40, 90, 230)), marked(w, h, (230, 160, 60)));
        for kind in [
            TransitionKind::Blinds { horizontal: true },
            TransitionKind::Blinds { horizontal: false },
            TransitionKind::Checker { horizontal: true },
            TransitionKind::Comb { horizontal: true },
            TransitionKind::Comb { horizontal: false },
        ] {
            // The bands of a comb that go down are off the slide at 0.6336 of its length, by the
            // measured rule: they are composed right before it, and nothing is left right after.
            let down = kind == TransitionKind::Comb { horizontal: false };
            for t in if down {
                [200, 500, 625]
            } else {
                [200, 500, 800]
            } {
                let change = Transition {
                    kind,
                    duration: 1000,
                    random: false,
                };
                let played = transition(&from, &into, &change, t).unwrap();
                let list = &played.frame.list;
                let raster = |items: &[Item]| {
                    let twice = Affine::scale(2.0, 2.0);
                    typecore_raster::render_items(list, &[], items, twice, 384, 216).unwrap()
                };
                let unit = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                let screen = Rect::from_min_max(pos2(0.0, 0.0), pos2(384.0, 216.0));
                let mut drawn = vec![0.0_f32; 384 * 216 * 3];
                let mut warps = 0;
                for item in &list.items {
                    let (wrap, inner) = unwrap(item, Some(list.bounds())).unwrap_or_else(|| {
                        let whole = Wrap {
                            at: Affine::IDENTITY,
                            opacity: 1.0,
                            clip: None,
                            ramp: None,
                            cover: None,
                        };
                        (whole, item.clone())
                    });
                    warps += usize::from(wrap.cover.is_some());
                    let picture = raster(std::slice::from_ref(&inner));
                    let mesh = wrapped_mesh(TextureId::default(), unit, &wrap, (w, h), 2.0, screen);
                    draw_over(&mut drawn, &mesh, picture.premultiplied(), (384, 216));
                }
                assert!(warps > 0, "{kind:?} at {t} ms: no warp is composed");
                let whole = raster(&list.items);
                let whole = whole.premultiplied();
                let off = (0..384 * 216)
                    .filter(|p| {
                        (0..3)
                            .any(|c| (drawn[p * 3 + c] - f32::from(whole[p * 4 + c])).abs() > 12.0)
                    })
                    .count();
                assert!(
                    off * 100 < 384 * 216,
                    "{kind:?} at {t} ms: {off} pixels of {} differ",
                    384 * 216
                );
            }
        }
        let comb = Transition {
            kind: TransitionKind::Comb { horizontal: false },
            duration: 1000,
            random: false,
        };
        let bands_at = |t| {
            let played = transition(&from, &into, &comb, t).unwrap();
            let items = &played.frame.list.items;
            items.iter().any(|i| matches!(i, Item::Warp(_)))
        };
        assert!(bands_at(633), "the bands of a comb are gone too early");
        assert!(!bands_at(634), "the bands of a comb stay too long");
    }

    #[test]
    fn a_warp_that_reads_past_the_page_is_drawn_into_the_picture() {
        let page = PageRect::new(0.0, 0.0, 100.0, 50.0);
        let corners = [
            Point::new(0.0, 0.0),
            Point::new(50.0, 0.0),
            Point::new(50.0, 50.0),
        ];
        let warp = |width: f64| {
            let cell = WarpCell {
                from: corners,
                to: corners,
                shade: 0.0,
            };
            Warp::new(
                Group::new(Vec::new()),
                PageRect::new(0.0, 0.0, width, 50.0),
                vec![cell],
            )
            .unwrap()
        };
        assert!(Cover::of_warp(&warp(100.0), page).is_some());
        assert!(Cover::of_warp(&warp(200.0), page).is_none());
    }

    #[test]
    fn a_solid_is_drawn_into_the_picture() {
        let page = PageRect::new(0.0, 0.0, 100.0, 50.0);
        let front = Plane {
            outline: PlaneOutline::Quad(page.corners()),
            sight: Sight::flat(0.0),
            paint: PlanePaint::Drawing,
            shading: None,
            beneath: false,
        };
        let solid = Solid::new(vec![front], Vec::new()).unwrap();
        let warp = Warp::over(Group::new(Vec::new()), page, solid).unwrap();
        assert!(Cover::of_warp(&warp, page).is_none());
    }

    #[test]
    fn parts_of_one_path_over_one_another_are_drawn_into_the_picture() {
        let square = |x: f64| Path::rect(PageRect::new(x, 0.0, 10.0, 10.0)).unwrap();
        let mask = |second: f64| {
            let mut els = square(0.0).elements().to_vec();
            els.extend_from_slice(square(second).elements());
            Mask {
                kind: MaskKind::Alpha,
                items: vec![Item::Path(PathItem::filled(
                    Path::new(els).unwrap(),
                    Fill {
                        paint: Paint::Solid(ResolvedColor::new(Rgb::new(255, 255, 255), 0.5)),
                        rule: FillRule::NonZero,
                    },
                ))],
            }
        };
        assert!(Cover::of_mask(&mask(10.0)).is_some(), "side by side");
        assert!(
            Cover::of_mask(&mask(5.0)).is_none(),
            "half over one another"
        );
    }

    #[test]
    fn parts_added_to_one_another_are_composed_only_side_by_side() {
        let part = |x: f64| {
            let mut part = Group::new(vec![Item::Path(PathItem::filled(
                Path::rect(PageRect::new(x, 0.0, 10.0, 10.0)).unwrap(),
                Fill {
                    paint: Paint::Solid(ResolvedColor::new(Rgb::new(255, 255, 255), 0.5)),
                    rule: FillRule::NonZero,
                },
            ))]);
            part.compose = Compose::Plus;
            Item::Group(part)
        };
        let mask = |second: f64| Mask {
            kind: MaskKind::Alpha,
            items: vec![Item::Group(Group::new(vec![part(0.0), part(second)]))],
        };
        assert!(Cover::of_mask(&mask(10.0)).is_some(), "side by side");
        assert!(
            Cover::of_mask(&mask(5.0)).is_none(),
            "half over one another"
        );
    }

    #[test]
    fn a_split_composed_from_its_picture_shows_what_its_mask_shows() {
        let (w, h) = (96.0, 54.0);
        let (from, into) = (filled(w, h, (0, 0, 255)), filled(w, h, (255, 0, 0)));
        for (horizontal, out) in [(false, true), (true, false)] {
            let split = Transition {
                kind: TransitionKind::Split { horizontal, out },
                duration: 1000,
                random: false,
            };
            for t in [150, 500, 850] {
                let played = transition(&from, &into, &split, t).unwrap();
                let list = &played.frame.list;
                let incoming = &list.items[1];
                let (wrap, inner) =
                    unwrap(incoming, None).expect("the incoming slide under its ramp");
                assert!(wrap.ramp.is_some(), "the split's mask is a ramp");
                // What the backend draws of the masked slide, and of its picture alone.
                let masked = typecore_raster::render_items(
                    list,
                    &[],
                    std::slice::from_ref(incoming),
                    Affine::IDENTITY,
                    96,
                    54,
                )
                .unwrap();
                let picture = typecore_raster::render_items(
                    list,
                    &[],
                    std::slice::from_ref(&inner),
                    Affine::IDENTITY,
                    96,
                    54,
                )
                .unwrap();
                let (m, p) = (masked.premultiplied(), picture.premultiplied());
                let ramp = wrap.ramp.as_ref().unwrap();
                let clip = wrap.clip.unwrap();
                for y in 0..54 {
                    for x in 0..96 {
                        let (cx, cy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                        let along = if ramp.across { cx } else { cy };
                        let inside = cx >= clip.x
                            && cx <= clip.right()
                            && cy >= clip.y
                            && cy <= clip.bottom();
                        let alpha = if inside { ramp.alpha(along, true) } else { 0.0 };
                        let i = ((y * 96 + x) * 4 + 3) as usize;
                        let want = f32::from(p[i]) * alpha * wrap.opacity;
                        assert!(
                            (want - f32::from(m[i])).abs() <= 3.0,
                            "split {horizontal} {out} at {t} ms, pixel {x},{y}: {} drawn, {want} composed",
                            m[i]
                        );
                    }
                }
            }
        }
    }
}
