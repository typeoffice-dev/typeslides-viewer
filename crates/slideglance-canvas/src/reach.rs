//! The box of device pixels a page's items can reach, which bounds the target they are
//! rasterised into, and the items that can draw inside a box.
//!
//! Bound: a raster target is the reach of its items, never past the target it is cut from: a
//! filter's reach is its region, past which it draws nothing.

use slideglance_draw::{Affine, Item, Rect as SlideRect};

/// A box of a target's device pixels: left, top, right and bottom, the last two past it.
pub(crate) type PixelBox = [usize; 4];

/// The bytes a raster target of `b` takes.
pub(crate) fn box_bytes(b: PixelBox) -> usize {
    (b[2] - b[0]) * (b[3] - b[1]) * 4
}

/// What an item can draw: nothing, or inside a box of slide px.
enum Reach {
    Nothing,
    Inside(SlideRect),
}

impl Reach {
    fn join(self, other: Reach) -> Reach {
        match (self, other) {
            (Reach::Nothing, r) | (r, Reach::Nothing) => r,
            (Reach::Inside(a), Reach::Inside(b)) => Reach::Inside(a.union(b)),
        }
    }
}

/// The device pixels of a target of `size` at `scale` pixels a slide px that `items` can draw
/// into, with two pixels for the edges' smoothing; `None` when they draw nothing.
pub(crate) fn reach(items: &[Item], scale: f64, size: [u32; 2]) -> Option<PixelBox> {
    let reach = items.iter().fold(Reach::Nothing, |r, item| {
        r.join(reach_of(item, Affine::IDENTITY))
    });
    let (w, h) = (size[0] as usize, size[1] as usize);
    match reach {
        Reach::Nothing => None,
        Reach::Inside(r) => {
            let edge = |v: f64, limit: usize| (v.max(0.0) as usize).min(limit);
            let x0 = edge((r.x * scale).floor() - 2.0, w);
            let y0 = edge((r.y * scale).floor() - 2.0, h);
            let x1 = edge((r.right() * scale).ceil() + 2.0, w);
            let y1 = edge((r.bottom() * scale).ceil() + 2.0, h);
            (x1 > x0 && y1 > y0).then_some([x0, y0, x1, y1])
        }
    }
}

/// What `item` can draw in slide px, `at` mapping its space to the slide's; `None` for
/// nothing.
pub(crate) fn item_reach(item: &Item, at: Affine) -> Option<SlideRect> {
    match reach_of(item, at) {
        Reach::Inside(r) => Some(r),
        Reach::Nothing => None,
    }
}

/// What `item` can draw in slide px, `at` mapping its space to the slide's.
fn reach_of(item: &Item, at: Affine) -> Reach {
    match item {
        Item::Path(p) => {
            let b = p.path.control_bounds();
            // A stroke reaches half its width out, a mitred corner its miter limit times that.
            let out = p
                .stroke
                .as_ref()
                .map_or(0.0, |s| s.width() * s.miter_limit().max(1.0) / 2.0);
            Reach::Inside(at.covering(inflate(b, out)))
        }
        Item::Glyphs(run) => {
            let em = run.size();
            let o = run.origin();
            let (mut x0, mut x1, mut y0, mut y1) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
            for g in run.glyphs() {
                x0 = x0.min(g.x);
                x1 = x1.max(g.x + g.advance.max(0.0));
                y0 = y0.min(g.y);
                y1 = y1.max(g.y);
            }
            // A glyph stands within two ems of its origin, turned or not.
            let out = 2.0 * em
                + run
                    .stroke
                    .as_ref()
                    .map_or(0.0, |s| s.width() * s.miter_limit().max(1.0) / 2.0);
            let b = SlideRect::new(o.x + x0, o.y + y0, x1 - x0, y1 - y0);
            Reach::Inside(at.covering(inflate(b, out)))
        }
        Item::Picture(p) => Reach::Inside(at.covering(p.dest())),
        // A warp draws only into the box its cells cover.
        Item::Warp(w) => w
            .bounds()
            .map_or(Reach::Nothing, |b| Reach::Inside(at.covering(b))),
        Item::Group(g) => {
            let here = at.then(g.transform);
            // A filter draws nothing past its region, however far its blur or offset reaches.
            let inside = match &g.filter {
                Some(filter) => Reach::Inside(here.covering(filter.region())),
                None => g
                    .items
                    .iter()
                    .fold(Reach::Nothing, |r, i| r.join(reach_of(i, here))),
            };
            match (inside, &g.clip) {
                (Reach::Inside(r), Some(clip)) => {
                    let c = here.covering(clip.path.control_bounds());
                    match intersect(r, c) {
                        Some(r) => Reach::Inside(r),
                        None => Reach::Nothing,
                    }
                }
                (r, _) => r,
            }
        }
    }
}

/// What the group keyed `key` among `items` (at any depth, each group's transform taken in)
/// can draw, in slide px; `None` when no group is so keyed or it draws nothing.
pub(crate) fn reach_of_key(items: &[Item], key: &str) -> Option<SlideRect> {
    fn find(items: &[Item], key: &str, at: Affine) -> Option<Reach> {
        items.iter().find_map(|item| match item {
            Item::Group(g) if g.key.as_ref().is_some_and(|k| k.as_str() == key) => {
                Some(reach_of(item, at))
            }
            Item::Group(g) => find(&g.items, key, at.then(g.transform)),
            _ => None,
        })
    }
    match find(items, key, Affine::IDENTITY)? {
        Reach::Inside(r) => Some(r),
        Reach::Nothing => None,
    }
}

/// The items of `items` that can draw inside `r` (slide px), in order: the others leave every
/// pixel there as it is, so drawing these alone gives the same pixels there.
pub(crate) fn items_reaching(items: &[Item], r: SlideRect) -> Vec<Item> {
    items
        .iter()
        .filter(|item| match reach_of(item, Affine::IDENTITY) {
            Reach::Inside(b) => intersect(b, r).is_some(),
            Reach::Nothing => false,
        })
        .cloned()
        .collect()
}

fn inflate(r: SlideRect, by: f64) -> SlideRect {
    SlideRect::new(r.x - by, r.y - by, r.width + 2.0 * by, r.height + 2.0 * by)
}

fn intersect(a: SlideRect, b: SlideRect) -> Option<SlideRect> {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let (x1, y1) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (x1 > x0 && y1 > y0).then(|| SlideRect::new(x0, y0, x1 - x0, y1 - y0))
}

#[cfg(test)]
mod tests {
    use slideglance_color::{ResolvedColor, Rgb};
    use slideglance_draw::{
        Fill, FillRule, Filter, Group, Input as FilterInput, Paint, Path, PathItem, Primitive,
    };

    use super::*;

    #[test]
    fn a_filtered_group_reaches_its_filter_region_not_the_whole_target() {
        let square = Item::Path(PathItem::filled(
            Path::rect(SlideRect::new(100.0, 100.0, 50.0, 50.0)).unwrap(),
            Fill {
                paint: Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0))),
                rule: FillRule::NonZero,
            },
        ));
        let blur = Primitive::GaussianBlur {
            input: FilterInput::SourceGraphic,
            std_dev_x: 4.0,
            std_dev_y: 4.0,
        };
        let mut shadow = Group::new(vec![square]);
        shadow.filter = Some(Box::new(
            Filter::new(SlideRect::new(80.0, 80.0, 90.0, 90.0), vec![blur]).unwrap(),
        ));
        let reach = reach(&[Item::Group(shadow)], 2.0, [1000, 1000]);
        assert_eq!(
            reach,
            Some([158, 158, 342, 342]),
            "the region at 2 px, with the edges"
        );
    }
}
